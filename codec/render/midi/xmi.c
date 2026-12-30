// SPDX-License-Identifier: GPL-3.0-only
// Miles XMIDI. Adapted from Fliptune DS/DSi player/formats.twl/midi/
// xmi.c and dos.c (see DOS.md). On 3DS an EVNT can borrow its source
// bytes, and finite nested FOR/NEXT sections expand into the event stream.
#include <stdlib.h>
#include <string.h>
#include "msynth.h"
#include "seq.h"
#include "tags.h"

enum {
    LIMIT = 3 << 20, MAX_TICK = 120 * 7200, MAX_EVENTS = 250000,
    MAX_BURST = 512, DEPTH = 8, MAX_DELAY_BYTES = 16 << 20
};

typedef struct {
    uint32_t pos, end;
} span_t;

typedef struct {
    decoder_t *d;
    unsigned chunks, songs, wanted;
    span_t selected;
} directory_t;

// All ends, including the root's, are at most INT32_MAX. Validate the size
// before adding it. A pad byte belongs to the parent, never to the events.
static bool chunk(directory_t *dir, span_t *parent, span_t *data, uint8_t *id)
{
    uint8_t h[8];
    decoder_t *d = dir->d;
    if (++dir->chunks > 32768 || !decoder_continue() || parent->end - parent->pos < 8 ||
        dio_seek(d, parent->pos, SEEK_SET) || dio_read(d, h, 8) != 8) return false;
    memcpy(id, h, 4);
    data->pos = parent->pos + 8;
    uint32_t size = be32(h + 4);
    if (size > parent->end - data->pos) return false;
    data->end = data->pos + size;
    parent->pos = data->end;
    if ((size & 1) && parent->pos < parent->end) parent->pos++;
    return true;
}

// A typed chunk starts with a four-character type, then its children.
static bool group(directory_t *dir, span_t *data, const char *type)
{
    uint8_t id[4];
    if (data->end - data->pos < 4 || dio_seek(dir->d, data->pos, SEEK_SET) ||
        dio_read(dir->d, id, 4) != 4 || memcmp(id, type, 4)) return false;
    data->pos += 4;
    return true;
}

// Keep the 3DS convention of counting each EVNT, even if several
// share one FORM. A CAT can contain a mixture of FORM and direct EVNT.
static bool sequence(directory_t *dir, span_t parent, bool catalog)
{
    if (!group(dir, &parent, "XMID")) return false;
    unsigned before = dir->songs;
    while (parent.pos < parent.end)
    {
        span_t data;
        uint8_t id[4];
        if (!chunk(dir, &parent, &data, id)) return false;
        if (!memcmp(id, "CAT ", 4)) return false;
        if (!memcmp(id, "FORM", 4))
        {
            if (!catalog || !sequence(dir, data, false)) return false;
        }
        else if (!memcmp(id, "EVNT", 4))
        {
            if (data.end == data.pos || ++dir->songs > 9999) return false;
            if (dir->songs == dir->wanted) dir->selected = data;
        }
        // TIMB, RBRN and unknown extensions belong to this group only.
    }
    return dir->songs > before;
}

static bool select_song(decoder_t *d, track_info_t *info, uint32_t *at, uint32_t *bytes)
{
    directory_t dir = { .d = d, .wanted = d->song ? d->song : 1 };
    span_t file = { 0, d->file_size }, root;
    uint8_t id[4];
    unsigned declared = 0;
    if (!chunk(&dir, &file, &root, id)) return false;
    if (!memcmp(id, "FORM", 4) && group(&dir, &root, "XDIR"))
    {
        while (root.pos < root.end)
        {
            span_t data;
            if (!chunk(&dir, &root, &data, id)) return false;
            if (!memcmp(id, "INFO", 4))
            {
                if (declared || data.end - data.pos < 2 || dio_read(d, id, 2) != 2) return false;
                declared = le16(id);
                if (!declared) return false;
            }
        }
        if (!declared || !chunk(&dir, &file, &root, id) || memcmp(id, "CAT ", 4)) return false;
    }
    bool catalog = !memcmp(id, "CAT ", 4);
    if ((!catalog && memcmp(id, "FORM", 4)) || !sequence(&dir, root, catalog)) return false;
    if ((declared && declared != dir.songs) || !dir.songs) return false;
    if (dir.wanted > dir.songs)
    {
        snprintf(d->error, sizeof(d->error), "No such song");
        return false;
    }
    info->songs = dir.songs;
    if (dir.songs > 1) info->tags.track = dir.wanted;
    *at = dir.selected.pos;
    *bytes = dir.selected.end - dir.selected.pos;
    return true;
}

typedef struct {
    uint32_t tick;
    uint8_t channel, key;
} gate_t;

typedef struct {
    const uint8_t *body;
    uint32_t tick;
    unsigned left;
} repeat_t;

typedef struct {
    seq_t *q;
    track_info_t *info;
    const uint8_t *p, *end;
    tempo_map_t clock;
    uint64_t frame;
    uint32_t tick;
    unsigned gates, depth, events, burst, delay_bytes;
    gate_t gate[HOLDS];         // Latest scheduled release first
    repeat_t repeat[DEPTH];
} score_t;

static bool advance(score_t *s, uint32_t tick)
{
    if (tick > MAX_TICK || s->q->failed || s->q->size > LIMIT) return false;
    uint64_t at = tempo_frame(&s->clock, tick);
    if (at / BLOCK != s->frame / BLOCK) s->burst = 0;
    s->frame = at;
    if (++s->burst > MAX_BURST || ++s->events > MAX_EVENTS) return false;
    return (s->events & 127) || decoder_continue();
}

static bool number(score_t *s, uint32_t *value)
{
    uint32_t v = 0;
    for (unsigned i = 0; i < 4 && s->p < s->end; i++)
    {
        unsigned b = *s->p++;
        v = (v << 7) | (b & 127);
        if (b < 128) { *value = v; return true; }
    }
    return false;
}

// Durations belong to strikes. An earlier deadline must not cut off a
// retrigger of the same key, even across a NEXT or an explicit note-off.
static bool note(score_t *s, unsigned ch, unsigned key, unsigned velocity, uint32_t length)
{
    for (unsigned i = 0; i < s->gates; i++)
    {
        gate_t *g = &s->gate[i];
        if (g->channel != ch || g->key != key) continue;
        memmove(g, g + 1, (--s->gates - i) * sizeof(*g));
        if (velocity) seq_put(s->q, s->frame, EV_OFF, ch, key, 0);
        break;
    }
    if (velocity)
    {
        if (s->gates == HOLDS || length > MAX_TICK - s->tick) return false;
        uint32_t expires = s->tick + length;
        unsigned i = s->gates++;
        while (i && s->gate[i-1].tick <= expires)
        {
            s->gate[i] = s->gate[i-1];
            i--;
        }
        s->gate[i] = (gate_t){expires, ch, key};
    }
    seq_put(s->q, s->frame, velocity ? EV_ON : EV_OFF, ch, key, velocity);
    return true;
}

static bool release_due(score_t *s, uint32_t until)
{
    while (s->gates && s->gate[s->gates-1].tick <= until)
    {
        gate_t *g = s->gate + --s->gates;
        if (!advance(s, g->tick)) return false;
        seq_put(s->q, s->frame, EV_OFF, g->channel, g->key, 0);
    }
    return true;
}

static bool control(score_t *s, unsigned ch, unsigned cc, unsigned value)
{
    seq_t *q = s->q;
    if (cc == 114) cc = 0;               // AIL patch bank
    else if (cc == 116)                  // FOR, zero means forever
    {
        if (s->depth == DEPTH) return false;
        if (!value)
        {
            if (s->depth || q->back) return false;
            seq_loop(q, s->frame);
        }
        s->repeat[s->depth++] = (repeat_t){s->p, s->tick, value};
        return true;
    }
    else if (cc == 117)                  // NEXT or BREAK
    {
        if (!s->depth) return false;
        repeat_t *loop = s->repeat + s->depth - 1;
        if (value < 64)
        {
            // The discarded marker is a no-op. A later FOR may now
            // install the active loop for the synthesizer.
            if (!loop->left) q->looped = false;
            s->depth--;
        }
        else if (!loop->left)
        {
            if (s->tick <= loop->tick) return false;
            seq_back(q, s->frame, 0);
            q->xmi_loop = true;
            s->depth--;
        }
        else if (--loop->left)
        {
            if (s->tick <= loop->tick) return false;
            loop->tick = s->tick;
            s->p = loop->body;
        }
        else s->depth--;
        return true;
    }
    else if ((cc >= 110 && cc <= 120) || (cc >= 32 && cc <= 46) || (cc >= 58 && cc <= 63))
        return true;                    // Driver callbacks and hardware controls
    seq_put(q, s->frame, EV_CC, ch, cc, value);
    return true;
}

static bool special(score_t *s, unsigned status)
{
    if (s->p == s->end || (status != 0xff && status != 0xf0 && status != 0xf7)) return false;
    unsigned kind = status == 0xff ? *s->p++ : 0;
    uint32_t n;
    if (!number(s, &n) || n > (uint32_t)(s->end - s->p)) return false;
    const uint8_t *p = s->p;
    s->p += n;
    if (status == 0xff)
    {
        if (kind == 0x2f)
        {
            if (n || s->depth) return false;
            s->p = NULL;
        }
        else if (kind == 3 && !s->info->tags.title[0])
            format_tag(s->info, "TITLE", TEXT_LEGACY, p, n < 256 ? n : 256);
        // The sequencer stays at 120 Hz, including after tempo metadata.
    }
    else if (status == 0xf0 && n && n <= 128 && p[n-1] == 0xf7)
    {
        for (unsigned i = 0; i < n - 1; i++) if (p[i] > 127) return false;
        seq_exclusive(s->q, s->frame, 0, p, n - 1);
    }
    return true;
}

static bool event(score_t *s)
{
    unsigned status = *s->p++;
    if (status >= 0xf0) return special(s, status);
    unsigned type = status >> 4, ch = status & 15;
    bool two = type != 12 && type != 13;
    if (s->end - s->p < 1 + (int)two) return false;
    unsigned a = *s->p++, b = two ? *s->p++ : 0;
    if (a > 127 || b > 127) return false;
    if (type == 11) return control(s, ch, a, b);
    if (type == 8 || type == 9)
    {
        uint32_t length = 0;
        if (type == 9 && !number(s, &length)) return false;
        return note(s, ch, a, type == 9 ? b : 0, length);
    }
    unsigned kind = type == 10 ? EV_POLY : type == 12 ? EV_PROGRAM : type == 13 ? EV_PRESSURE : EV_BEND;
    seq_put(s->q, s->frame, kind, ch, a, b);
    return true;
}

static bool parse(score_t *s, seq_t *q, track_info_t *info, const uint8_t *events, uint32_t n)
{
    memset(s, 0, sizeof(*s));
    s->q = q;
    s->info = info;
    s->p = events;
    s->end = events + n;
    tempo_change(&s->clock, 0, ((uint64_t)SYNTH_RATE << 24) / 120);
    while (s->p)
    {
        // No running status. Bound the work even when a repeated sequence
        // contains a long delay encoded as thousands of zero bytes.
        while (s->p < s->end && *s->p < 128)
        {
            s->tick += *s->p++;
            if (s->tick > MAX_TICK || ++s->delay_bytes > MAX_DELAY_BYTES) return false;
            if (!(s->delay_bytes & 4095) && !decoder_continue()) return false;
        }
        if (s->p == s->end || !release_due(s, s->tick) || !advance(s, s->tick) || !event(s)) return false;
    }
    if (!release_due(s, MAX_TICK)) return false;
    seq_finish(q, s->frame);
    return !q->failed && q->size <= LIMIT;
}

int xmi_read(decoder_t *d, seq_t *q, track_info_t *info)
{
    uint8_t head[12];
    if (dio_seek(d, 0, SEEK_SET) || dio_read(d, head, sizeof(head)) != sizeof(head)) return SMF_NONE;
    bool form = !memcmp(head, "FORM", 4);
    if (!(form && !memcmp(head + 8, "XDIR", 4)) &&
        !((form || !memcmp(head, "CAT ", 4)) && !memcmp(head + 8, "XMID", 4))) return SMF_NONE;
    memcpy(info->codec, "XMI", 4);
    uint32_t at, n;
    if (!select_song(d, info, &at, &n)) return SMF_BAD;
    if (n > LIMIT)
    {
        snprintf(d->error, sizeof(d->error), "File too large");
        rnd_blame(RND_MEMORY);
        return SMF_BAD;
    }

    // Read only the selected EVNT. Uncompressed memory sources already
    // own the bytes throughout open, so they do not need another copy.
    int result = SMF_BAD;
    score_t *s = malloc(sizeof(*s));
    uint8_t *storage = d->data ? NULL : malloc(n);
    if (!s || (!d->data && !storage)) { q->failed = true; goto out; }
    if (storage)
    {
        if (dio_seek(d, at, SEEK_SET)) goto out;
        for (uint32_t done = 0; done < n;)
        {
            uint32_t part = n - done < 16384 ? n - done : 16384;
            if (!decoder_continue() || dio_read(d, storage + done, part) != part) goto out;
            done += part;
        }
    }
    const uint8_t *events = storage ? storage : d->data + at;
    seq_t count = {.count = true};
    seq_t *measure = q->count ? q : &count;
    if (!parse(s, measure, info, events, n)) goto out;
    // A setup sequence without notes must not hide the rest of the album.
    if (!measure->notes && !(q->count && !d->song && info->songs > 1)) goto out;
    if (!q->count)
    {
        q->room = count.size + 8;
        q->data = malloc(q->room);
        if (!q->data) { q->failed = true; goto out; }
        if (!parse(s, q, info, events, n) || q->size != count.size) goto out;
    }
    result = SMF_OK;
out:
    free(storage);
    free(s);
    return result;
}
