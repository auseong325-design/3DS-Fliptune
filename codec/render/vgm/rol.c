// SPDX-License-Identifier: LGPL-2.1-or-later
/*
 * Adplug - Replayer for many OPL2/OPL3 audio file formats.
 * Copyright (C) 1999 - 2006 Simon Peter, <dn.tlp@gmx.net>, et al.
 *
 * This library is free software; you can redistribute it and/or
 * modify it under the terms of the GNU Lesser General Public
 * License as published by the Free Software Foundation; either
 * version 2.1 of the License, or (at your option) any later version.
 *
 * This library is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
 * Lesser General Public License for more details.
 *
 * You should have received a copy of the GNU Lesser General Public
 * License along with this library; if not, write to the Free Software
 * Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston, MA  02110-1301  USA
 *
 * composer.cpp - AdLib Visual Composer synth class by OPLx <oplx@yahoo.com>
 *                with improvements by Stas'M <binarymaster@mail.ru> and Jepael
 *
 * Source references ADLIB.C from Adlib MSC SDK.
 */
// Modified by Fliptune, 2026-12-26: Visual Composer timeline and locally supplied BNK instruments.
#include "log.h"
#include <strings.h>

// Modified by Fliptune, 2026-12-27. Measure pitch from register writes.
#include "rol_pitch.h"

typedef struct {
    const uint8_t *next;
    unsigned left;
} events_t;

typedef struct {
    const uint8_t *notes;
    events_t ins, vol, bend;
    unsigned end, change;
    uint8_t volume, level, note, hi;
    int pitch;
    bool on;
} voice_t;

typedef struct {
    log_t *l;
    voice_t v[11];
    bool drums, failed;
    unsigned rhythm;
} composer_t;

static void write_opl(composer_t *c, unsigned reg, unsigned value)
{
    if (!c->failed && !emit(c->l,90,reg,value)) c->failed = true;
}

static void frequency(composer_t *c, unsigned i, int note, bool key)
{
    voice_t *v = &c->v[i];
    int total = note*25+v->pitch;
    int k = total < 0 ? 0 : total/25 > 95 ? 95 : total/25;
    int delta = (total%25+25)%25;
    unsigned f = tuning[delta][k%12];
    v->note = note;
    v->on = key;
    v->hi = k/12*4+(f>>8);
    write_opl(c,160+i,f);
    write_opl(c,176+i,v->hi+(key ? 32 : 0));
}

static void note_on(composer_t *c, unsigned i, unsigned note)
{
    voice_t *v = &c->v[i];
    v->on = false;
    if (!c->drums || i<6) {
        write_opl(c,176+i,v->hi);
        if (note) frequency(c,i,(int)note-12,true);
    } else {
        unsigned bit = 1u<<(10-i);
        write_opl(c,189,c->rhythm &= ~bit);
        if (note) {
            if (i==6 || i==8) frequency(c,i,(int)note-12,false);
            if (i==8) frequency(c,7,(int)note-5,false);
            write_opl(c,189,c->rhythm |= bit);
        }
    }
}

static unsigned output(const voice_t *v)
{
    return (v->level&192) | (63-(2*v->volume*(63-(v->level&63))+127)/254);
}

static unsigned op(unsigned i, bool drum)
{
    static const uint8_t melodic[] = {0,1,2,8,9,10,16,17,18};
    static const uint8_t percussion[] = {20,18,21,17};
    return drum ? percussion[i-7] : melodic[i];
}

static void instrument(composer_t *c, unsigned i, const uint8_t *patch)
{
    bool drum = c->drums && i>=7;
    for (unsigned part=0; part<(drum ? 1 : 2); ++part) {
        unsigned addr = op(i,drum)+3*part;
        const uint8_t *a = patch+2+13*part;
        write_opl(c,32+addr,(a[9]<<7)|(a[10]<<6)|(a[5]<<5)|(a[11]<<4)|a[1]);
        c->v[i].level = (a[0]<<6)|a[8];
        write_opl(c,64+addr,part || drum ? output(c->v+i) : c->v[i].level);
        write_opl(c,96+addr,(a[3]<<4)|a[6]);
        write_opl(c,128+addr,(a[4]<<4)|a[7]);
        if (!part && !drum) write_opl(c,192+i,(a[2]<<1)|(a[12]^1));
        write_opl(c,224+addr,patch[28+part]);
    }
}

static bool array(events_t *a, const uint8_t **p, const uint8_t *end, unsigned width)
{
    if (end-*p<2) return false;
    a->left = le16(*p);
    *p += 2;
    if (a->left*width>end-*p) return false;
    a->next = *p;
    *p += a->left*width;
    return true;
}

static const uint8_t *event(events_t *a, unsigned tick, unsigned width)
{
    if (!a->left || le16(a->next)!=tick) return NULL;
    const uint8_t *data = a->next+2;
    --a->left;
    a->next += width;
    return data;
}

static float real32(const uint8_t *src)
{
    float f;
    memcpy(&f,src,4);
    return f;
}

static bool visual(log_t *l, const uint8_t *p, unsigned n, const uint8_t *bank, unsigned size)
{
    if (n<201 || le32(p)!=0x40000 || p[53]>1 || size<20 || memcmp(bank+2,"ADLIB-",6)) return false;
    unsigned count = le16(bank+10), names = le32(bank+12), data = le32(bank+16);
    if (names>size || count*12>size-names || data>size) return false;
    unsigned beat = le16(p+44);
    float base = (beat>60 ? 60 : beat)*real32(p+197);
    float hz = base/60;
    composer_t c = {.l=l,.drums=!p[53]};
    const uint8_t *end = p+n;
    p += 201;
    events_t tempo;
    if (!array(&tempo,&p,end,6)) return false;
    unsigned voices = c.drums ? 11 : 9, last = 0;
    for (unsigned i=0; i<voices; i++) {
        voice_t *v = c.v+i;
        if (end-p<17) return false;
        v->volume = 127;
        v->end = le16(p+15);
        if (v->end>32767) return false;
        if (v->end>last) last = v->end;
        p += 17;
        v->notes = p;
        for (unsigned at=0; at<v->end; p+=4) {
            if (end-p<4 || !le16(p+2) || le16(p)>127) return false;
            at += le16(p+2);
        }
        events_t *groups[] = {&v->ins,&v->vol,&v->bend};
        for (unsigned j=0; j<3; j++) {
            if (end-p<15) return false;
            p += 15;
            if (!array(groups[j],&p,end,j ? 6 : 14)) return false;
        }
    }
    put32(l->data+0x50,3579545);
    write_opl(&c,1,32);
    write_opl(&c,189,c.rhythm = c.drums ? 32 : 0);
    if (c.drums) {
        frequency(&c,8,24,false);
        frequency(&c,7,31,false);
    }
    unsigned comparisons = 0;
    for (unsigned t=0; t<=last; t++) {
        const uint8_t *ev = event(&tempo,t,6);
        if (ev) {
            hz = base*real32(ev)/60;
            l->fraction = 0;
        }
        if (!(hz>=0.1f && hz<=10000)) return false;
        for (unsigned i=0; i<voices; i++) {
            voice_t *v = c.v+i;
            if (!v->end || t>v->end) continue;
            if ((ev=event(&v->ins,t,14))) {
                unsigned j;
                for (j=0; j<count; j++) {
                    if (++comparisons>2000000) return false;
                    const uint8_t *entry = bank+names+12*j;
                    if (!entry[2] || strncasecmp((const char *)entry+3,(const char *)ev,8)) continue;
                    unsigned off = 30*le16(entry);
                    if (off+30>size-data) return false;
                    instrument(&c,i,bank+data+off);
                    break;
                }
                if (j==count) return false;
            }
            if ((ev=event(&v->vol,t,6))) {
                float volume = real32(ev);
                if (!(volume>=0 && volume<=1)) return false;
                v->volume = 127*volume;
                bool drum = c.drums && i>=7;
                write_opl(&c,64+op(i,drum)+(drum ? 0 : 3),output(v));
            }
            if (t==v->end) { note_on(&c,i,0); continue; }
            if (t==v->change) {
                note_on(&c,i,le16(v->notes));
                v->change += le16(v->notes+2);
                v->notes += 4;
            }
            if ((ev=event(&v->bend,t,6)) && (!c.drums || i<6)) {
                float bend = real32(ev);
                if (!(bend>=0 && bend<=2)) return false;
                int pitch = bend==1 ? 8192 : (int)(8191*bend);
                v->pitch = (pitch-8192)*25/8192;
                frequency(&c,i,v->note,v->on);
            }
        }
        if (c.failed || (t<last && !elapse(l,1,10000,(unsigned)(hz*10000+0.5f)))) return false;
    }
    return last!=0;
}

bool rol(log_t *l, const char *path, const uint8_t *p, unsigned n)
{
    decoder_t *side = NULL;
    const char *dot = path ? strrchr(path,'.') : NULL;
    if (dot && dot-path<=250 && *path!='*') {
        char name[256];
        memcpy(name,path,dot-path);
        memcpy(name+(dot-path),".bnk",5);
        side = rnd_side(name);
        if (!side) {
            memcpy(name+(dot-path),".BNK",5);
            side = rnd_side(name);
        }
    }
    if (!side) side = rnd_side("standard.bnk");
    if (!side) side = rnd_side("STANDARD.BNK");
    if (!side) { rnd_blame(RND_MISSING); return false; }
    unsigned size = side->file_size;
    uint8_t *bank = size<=4194304 ? malloc(size) : NULL;
    bool ok = bank && dio_read(side,bank,size)==size && visual(l,p,n,bank,size);
    free(side);
    free(bank);
    return ok;
}
