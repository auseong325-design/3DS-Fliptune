// Plays a file as the player does, for the tests of the earlier edition (suite.sh), which know what has to come out.
//   decode info|probe FILE[*SONG]          what the file says about itself
//   decode raw FILE OUT                    all of it at the rate of the chips, 16 bits in the upper half
//   decode seek|exact FILE FRAME N OUT     N frames from there on
//   decode stress FILE [SECONDS]           jumps against playing through
//   decode survive FILE                    anything but a crash
#include <dirent.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <strings.h>
#undef MAX_INPUT
#include "render.c"

typedef struct { char folder[512], name[256]; FILE *file[64]; int count; } place_t;
typedef struct { rnd_t *song; place_t place; uint8_t *bytes; track_info_t info; char error[64]; int why; } play_t;

// What the shell opens beside a song (crates/shell/src/song.rs)
static int open_beside(void *user, const char *name, uint32_t *size)
{
    place_t *p = user;
    char path[1024];
    snprintf(path, sizeof(path), "%s/%s", p->folder, strcmp(name, RND_SELF) ? name : p->name);
    if (!strcmp(name, RND_BANK)) snprintf(path, sizeof(path), "%s", getenv("BANK"));
    else if (name[0] == '*' && strcmp(name, RND_SELF)) {
        struct dirent **all;
        int n = scandir(p->folder, &all, NULL, alphasort), left = name[1] - '0';
        path[0] = 0;
        for (int i = 0; i < n; i++) {
            const char *dot = strrchr(all[i]->d_name, '.');
            if (dot && !strcasecmp(dot, strchr(name, '.')) && !left--) snprintf(path, sizeof(path), "%s/%s", p->folder, all[i]->d_name);
            free(all[i]);
        }
        if (n >= 0) free(all);
    }
    FILE *f = p->count < 64 ? fopen(path, "rb") : NULL;
    if (!f || fseek(f, 0, SEEK_END)) return -1;
    *size = ftell(f);
    p->file[p->count] = f;
    return p->count++;
}
static int read_beside(void *user, int i, uint32_t at, void *to, uint32_t n)
{
    place_t *p = user;
    return i < 0 || i >= p->count || fseek(p->file[i], at, SEEK_SET) || fread(to, 1, n, p->file[i]) != n;
}
static int kind_of(const char *name)
{
    static const char *const kinds[] = {
        [RND_MIDI] = "mid midi rmi kar rcp r36 g36 g18", [RND_GME] = "nsf nsfe gbs spc hes ay sap kss", [RND_VGM] = "vgm vgz gym",
        [RND_SID] = "sid psid rsid", [RND_SDAT] = "sdat sseq ncsf minincsf 2sf mini2sf", [RND_GSF] = "gsf minigsf",
        [RND_PSF] = "psf minipsf"};
    const char *dot = strrchr(name, '.');
    for (int k = RND_MIDI; dot && k <= RND_PSF; k++) {
        char list[64], *save;
        snprintf(list, sizeof(list), "%s", kinds[k] ? kinds[k] : "");
        for (char *w = strtok_r(list, " ", &save); w; w = strtok_r(NULL, " ", &save)) if (!strcasecmp(w, dot + 1)) return k;
    }
    return RND_XMP;
}
static void shut(play_t *p)
{
    rnd_close(p->song);
    free(p->bytes);
    for (int i = 0; i < p->place.count; i++) fclose(p->place.file[i]);
    p->place.count = 0;
}
// Once at any rate, to learn the one of its chips, then at that. In between the decoder alone is asked what it says.
static bool start_path(play_t *p, const char *path)
{
    const char *slash = strrchr(path, '/'), *base = slash ? slash + 1 : path, *star = strrchr(base, '*');
    unsigned song = star ? atoi(star + 1) : 0;
    snprintf(p->place.folder, sizeof(p->place.folder), "%.*s", slash ? (int)(slash - path) : 1, slash ? path : ".");
    snprintf(p->place.name, sizeof(p->place.name), "%.*s", star ? (int)(star - base) : (int)strlen(base), base);
    int kind = kind_of(p->place.name);
    uint32_t size = 0;
    int self = open_beside(&p->place, RND_SELF, &size);
    if (self < 0 || !size) return snprintf(p->error, sizeof(p->error), "No file"), false;
    if (kind < RND_SDAT) {
        // Exactly as long as the file, so that reading beyond it is noticed
        p->bytes = malloc(size);
        if (read_beside(&p->place, self, 0, p->bytes, size)) return false;
    }
    rnd_options o = {.user = &p->place, .name = p->place.name, .open = open_beside, .read = read_beside, .why = &p->why};
    rnd_t *r = calloc(1, sizeof(*r));
    static const decoder_ops_t *const ops[] = {
        NULL, &xmp_ops, &midi_ops, &gme_ops, &vgm_ops, &sid_ops, NULL, &sdat_ops, &gsf_ops, &psf_ops};
    r->opt = o;
    r->opt.budget = 32 << 20;
    r->used = sizeof(*r);
    active = r;
    patience = -1;
    decoder_t *d = &r->d, *side = p->bytes ? NULL : rnd_side(RND_SELF);
    *d = side ? *side : (decoder_t){.data = p->bytes, .file_size = size};
    d->ops = ops[kind];
    d->path = p->place.name;
    d->song = song;
    bool ok = d->ops->open(d, &p->info);
    snprintf(p->error, sizeof(p->error), "%s", d->error[0] ? d->error : "Damaged");
    if (d->priv) d->ops->close(d);
    rnd_free(side);
    if (r->used != sizeof(*r)) abort();     // Something was not given back
    active = NULL;
    free(r);
    if (p->info.songs > 1) p->info.tags.track = song ? song : kind == RND_SID ? p->bytes[16] << 8 | p->bytes[17] : 1;
    p->song = rnd_open_with(kind, p->bytes, p->bytes ? size : 0, song, ok ? p->info.rate : 32000, &o);
    if (!!p->song != ok) abort();
    return ok;
}
static int take(play_t *p, int32_t *out, int n)
{
    int got = rnd_read(p->song, out, n);
    if (got > n) abort();
    if (p->info.channels == 1) for (int i = 0; i < got; i++) out[i] = out[2 * i];
    return got;
}
static uint32_t next(uint32_t *s)
{
    *s ^= *s << 13;
    *s ^= *s >> 17;
    return *s ^= *s << 5;
}
static int survive(play_t *p)
{
    static int32_t buf[4096 * 2];
    uint32_t seed = 1;
    for (int round = 0; round < 6; round++) {
        for (int k = 0; k < 24 && take(p, buf, 1 + next(&seed) % 4096) > 0; k++);
        rnd_seek(p->song, next(&seed) % (rnd_info(p->song)->frames + 100));
    }
    return 0;
}
static int stress(play_t *p, int seconds)
{
    int ch = p->info.channels;
    long cap = (long)p->info.rate * seconds, n = 0, moved = 0, compared = 0;
    int32_t *ref = calloc(cap + 5000, 8), *part = malloc(5777 * 8);
    uint32_t seed = 7;
    for (int got; n < cap; n += got) {
        got = take(p, ref + n * ch, next(&seed) % 3 ? 1 + next(&seed) % 4999 : 1 + next(&seed) % 40);
        if (got <= 0) break;
    }
    double worst = 0, noise = 0, power = 1;
    for (int k = 0; k < 24 && n > 10; k++) {
        long at = k == 0 ? 0 : k == 1 ? n - 5 : next(&seed) % n, got = 0;
        // The player goes in small steps.
        int there;
        while (!(there = rnd_approach(p->song, at, 16)));
        moved += there < 0;
        for (int r; got < 5000 && (r = take(p, part + got * ch, 777)) > 0; got += r);
        if (at + got > n) got = n - at;
        for (long i = 0; i < got * ch; i++) {
            double a = ref[at * ch + i] / 2147483648.0, e = part[i] / 2147483648.0 - a;
            if (e < 0 ? -e > worst : e > worst) worst = e < 0 ? -e : e;
            noise += e * e;
            power += a * a;
        }
        compared += got;
    }
    printf("frames=%ld moved=%ld compared=%ld worst=%.8f ratio=%.1e\n", n, moved, compared, worst, noise / power);
    free(ref);
    free(part);
    return 0;
}

int main(int argc, char **argv)
{
    if (argc < 3) return 1;
    static play_t p;
    const char *mode = argv[1];
    bool ok = start_path(&p, argv[2]);
    int end = 0;
    if (!strcmp(mode, "survive")) end = ok ? survive(&p) : 0;
    else if (!ok) fprintf(stderr, "open failed: %s\n", p.error), end = 2;
    else if (!strcmp(mode, "stress")) end = stress(&p, argc > 3 ? atoi(argv[3]) : 20);
    else if (!strcmp(mode, "info") || !strcmp(mode, "probe")) {
        const track_info_t *t = &p.info;
        printf("codec=%s rate=%d channels=%d bits=16 gapless=%d frames=%llu track=%u loops=%d\ntitle=%s\nartist=%s\nalbum=%s\n", t->codec,
               t->rate, t->channels, t->gapless, (unsigned long long)rnd_info(p.song)->frames, t->tags.track, t->loops,
               t->tags.title, t->tags.artist, t->tags.album);
        if (*mode == 'p') printf("songs=%u\n", rnd_info(p.song)->songs);
    } else {
        static int32_t buf[4096 * 2];
        bool all = !strcmp(mode, "raw");
        long total = 0, limit = all ? LONG_MAX : atol(argv[4]);
        if (!all && rnd_seek(p.song, strtoull(argv[3], NULL, 10))) end = 3;
        FILE *out = fopen(argv[all ? 3 : 5], "wb");
        for (int n; out && total < limit && (n = take(&p, buf, limit - total < 4096 ? limit - total : 4096)) > 0; total += n) {
            for (int i = 0; i < n * p.info.channels; i++)
                buf[i] = buf[i] > INT32_MAX - 0x8000 ? 0x7fff0000 : (buf[i] + 0x8000) & ~0xffff;
            fwrite(buf, 4 * p.info.channels, n, out);
        }
        if (!out || ferror(out) || fclose(out)) end = 4;
        printf("frames=%ld\n", total);
    }
    shut(&p);
    return end;
}
