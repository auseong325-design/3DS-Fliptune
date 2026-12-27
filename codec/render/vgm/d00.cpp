// SPDX-License-Identifier: LGPL-2.1-or-later
/*
 * Adplug - Replayer for many OPL2/OPL3 audio file formats.
 * Copyright (C) 1999 - 2008 Simon Peter, <dn.tlp@gmx.net>, et al.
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
 * d00.c - D00 Player by Simon Peter <dn.tlp@gmx.net>
 *
 * NOTES:
 * Sorry for the goto's, but the code looks so much nicer now.
 * I tried it with while loops but it was just a mess. If you
 * can come up with a nicer solution, just tell me.
 *
 * BUGS:
 * Hard restart SR is sometimes wrong
 */

// Modified by Fliptune, 2026-12-26: all references checked against the containing byte array.
// Bound chained orders, jumps, and effects, even for an empty looping pattern.
#include <stdlib.h>
extern "C" {
#ifndef _Static_assert
#define _Static_assert static_assert
#endif
#include "log.h"
}
static const unsigned char op_table[] = {0,1,2,8,9,10,16,17,18};
struct Word { uint8_t bytes[2]; };
static unsigned LE_WORD(const Word *p) { return le16(p->bytes); }
#define INDEX_OK(ptr, idx) ((ptr) && ((size_t)((const uint8_t *)(ptr)-filedata)+((idx)+1u)*sizeof(*(ptr))<=filesize))
#define HIBYTE(val) ((val)>>8)
#define LOBYTE(val) ((val)&255)
static const unsigned short notetable[] = {340,363,385,408,432,458,485,514,544,577,611,647};

struct Cd00Player {
  log_t *log;
  unsigned work;
  bool failed, loop;
  void write(unsigned reg, unsigned val) {
    if (!failed && !emit(log,90,reg,val)) failed = true;
  }
  bool update();
  struct {
    const Word *order;
    unsigned short ordpos,pattpos,del,speed,rhcnt,key,freq,inst,
      spfx,ispfx,irhcnt;
    signed short	transpose,slide,slideval,vibspeed;
    unsigned char	seqend,vol,vibdepth,fxdel,modvol,cvol,levpuls,
      frameskip,nextnote,note,ilevpuls,trigger,fxflag;
  } channel[9];

  const struct Sinsts {
    unsigned char data[11],tunelev,timer,sr,dummy[2];
  } *inst;

  const struct Sspfx {
    Word instnr;
    signed char halfnote;
    unsigned char modlev;
    signed char modlevadd;
    unsigned char duration;
    Word ptr;
  } *spfx;

  const struct Slevpuls {
    unsigned char level;
    signed char voladd;
    unsigned char duration,ptr;
  } *levpuls;

  unsigned char songend,version,cursubsong;
  const Word *seqptr;
  const uint8_t *filedata;
  unsigned filesize;
  void setvolume(unsigned char chan);
  void setfreq(unsigned char chan);
  void setinst(unsigned char chan);
  void playnote(unsigned char chan);
  void vibrato(unsigned char chan);
};

bool Cd00Player::update()
{
  unsigned char	c,cnt,trackend=0,fx,note;
  unsigned short ord,buf,fxop,pattpos;

  const Word *patt;
  // effect handling (timer dependent)
  for(c=0;c<9;c++) {
    channel[c].slideval += channel[c].slide; setfreq(c);	// sliding
    vibrato(c);	// vibrato

    if (channel[c].spfx != 0xffff) do {	// SpFX
      if(channel[c].fxdel)
	channel[c].fxdel--;
      else {
	channel[c].spfx = LE_WORD(&spfx[channel[c].spfx].ptr);
	if (channel[c].spfx == 0xffff || !INDEX_OK(spfx, channel[c].spfx)) {
	  channel[c].spfx = 0xffff;
	  break;
	}
	channel[c].fxdel = spfx[channel[c].spfx].duration;
	channel[c].inst = LE_WORD(&spfx[channel[c].spfx].instnr) & 0xfff;
            if (!INDEX_OK(inst,channel[c].inst)) { failed = true; return false; }
	if(spfx[channel[c].spfx].modlev != 0xff)
	  channel[c].modvol = spfx[channel[c].spfx].modlev;
	setinst(c);
	if(LE_WORD(&spfx[channel[c].spfx].instnr) & 0x8000)	// locked frequency
	  note = spfx[channel[c].spfx].halfnote;
	else							// unlocked frequency
	  note = spfx[channel[c].spfx].halfnote + channel[c].note;
	channel[c].freq = notetable[note%12] + ((note/12) << 10);
	setfreq(c);
      }
      channel[c].modvol += spfx[channel[c].spfx].modlevadd; channel[c].modvol &= 63;
      setvolume(c);
    } while (0);

    if(channel[c].levpuls != 0xff) {	// Levelpuls
      if(channel[c].frameskip)
	channel[c].frameskip--;
      else if (INDEX_OK(inst, channel[c].inst)) {
	channel[c].frameskip = inst[channel[c].inst].timer;
	if(channel[c].fxdel)
	  channel[c].fxdel--;
	else if (INDEX_OK(levpuls, channel[c].levpuls)) {
	  channel[c].levpuls = levpuls[channel[c].levpuls].ptr - 1;
          if (!INDEX_OK(levpuls,channel[c].levpuls)) { failed = true; return false; }
	  channel[c].fxdel = levpuls[channel[c].levpuls].duration;
	  if(levpuls[channel[c].levpuls].level != 0xff)
	    channel[c].modvol = levpuls[channel[c].levpuls].level;
	}
	channel[c].modvol += levpuls[channel[c].levpuls].voladd; channel[c].modvol &= 63;
	setvolume(c);
      }
    }
  }

  // song handling
  for(c=0;c<9;c++)
    if(version < 3 ? channel[c].del : channel[c].del <= 0x7f) {
      if(version == 4)	// v4: hard restart SR
	if(INDEX_OK(inst,channel[c].inst) && channel[c].del == inst[channel[c].inst].timer)
	  if(channel[c].nextnote)
	    write(0x83 + op_table[c], inst[channel[c].inst].sr);
      if(version < 3)
	channel[c].del--;
      else
	if(channel[c].speed)
	  channel[c].del += channel[c].speed;
	else {
	  channel[c].seqend = 1;
	  continue;
	}
    } else {
      if(channel[c].speed) {
	if(version < 3)
	  channel[c].del = channel[c].speed;
	else {
	  channel[c].del &= 0x7f;
	  channel[c].del += channel[c].speed;
	}
      } else {
	channel[c].seqend = 1;
	continue;
      }
      if(channel[c].rhcnt) {	// process pending REST/HOLD events
	channel[c].rhcnt--;
	continue;
      }
    readorder:
      if (++work>1000000) { failed = true; return false; }
      // process arrangement (orderlist)
      if (!INDEX_OK(channel[c].order, channel[c].ordpos)) {
	channel[c].seqend = 1; continue;
      }
      ord = LE_WORD(&channel[c].order[channel[c].ordpos]);
      switch(ord) {
      case 0xfffe: channel[c].seqend = 1; continue;	// end of arrangement stream
      case 0xffff:		// jump to order
        loop = true;
	channel[c].seqend = 1;
	if (!INDEX_OK(channel[c].order, channel[c].ordpos + 1)) continue;
	channel[c].ordpos = LE_WORD(&channel[c].order[channel[c].ordpos + 1]);
	goto readorder;
      default:
	if(ord >= 0x9000) {	// set speed
	  channel[c].speed = ord & 0xff;
	  if (channel[c].ordpos > 0)
	    ord = LE_WORD(&channel[c].order[channel[c].ordpos - 1]);
	  else
	    ord = 0;
	  channel[c].ordpos++;
	} else
	  if(ord >= 0x8000) {	// transpose track
	    channel[c].transpose = ord & 0xff;
	    if(ord & 0x100)
	      channel[c].transpose = -channel[c].transpose;
	    if (!INDEX_OK(channel[c].order, channel[c].ordpos + 1)) {
	      channel[c].seqend = 1; continue;
	    }
	    ord = LE_WORD(&channel[c].order[++channel[c].ordpos]);
	  }
	if (!INDEX_OK(seqptr, ord) || LE_WORD(&seqptr[ord]) + 2U > filesize) {
	  channel[c].seqend = 1; continue;
	}
	patt = (const Word *)(filedata + LE_WORD(&seqptr[ord]));
	break;
      }
    channel[c].fxflag = 0;
    readseq:
      if (++work>1000000) { failed = true; return false; }
      // process sequence (pattern)
      if(!version)	// v0: always initialize rhcnt
	channel[c].rhcnt = channel[c].irhcnt;
      pattpos = INDEX_OK(patt, channel[c].pattpos) ?
	LE_WORD(&patt[channel[c].pattpos]) : 0xffff;
      if(pattpos == 0xffff) {	// pattern ended?
	channel[c].pattpos = 0;
	channel[c].ordpos++;
	goto readorder;
      }
      cnt = HIBYTE(pattpos);
      note = LOBYTE(pattpos);
      fx = pattpos >> 12;
      fxop = pattpos & 0x0fff;
      channel[c].pattpos++;
      pattpos = INDEX_OK(patt, channel[c].pattpos) ?
	LE_WORD(&patt[channel[c].pattpos]) : 0;
      channel[c].nextnote = LOBYTE(pattpos) & 0x7f;
      if(version ? cnt < 0x40 : !fx) {	// note event
	switch(note) {
	case 0:						// REST event
	case 0x80:
	  if(!note || version) {
	    channel[c].key = 0;
	    setfreq(c);
	  }
	  // fall through...
	case 0x7e:					// HOLD event
	  if(version)
	    channel[c].rhcnt = cnt;
	  channel[c].nextnote = 0;
	  break;
	default:					// play note
	  // restart fx
	  if(!(channel[c].fxflag & 1))
	    channel[c].vibdepth = 0;
	  if(!(channel[c].fxflag & 2))
	    channel[c].slideval = channel[c].slide = 0;

	  if(version) {	// note handling for v1 and above
	    if(note > 0x80)	// locked note (no channel transpose)
	      note -= 0x80;
	    else			// unlocked note
	      note += channel[c].transpose;
	    channel[c].note = note;	// remember note for SpFX

	    if (channel[c].ispfx != 0xffff && cnt < 0x20 &&
		INDEX_OK(spfx, channel[c].ispfx)) {	// reset SpFX
	      channel[c].spfx = channel[c].ispfx;
	      if(LE_WORD(&spfx[channel[c].spfx].instnr) & 0x8000)	// locked frequency
		note = spfx[channel[c].spfx].halfnote;
	      else												// unlocked frequency
		note += spfx[channel[c].spfx].halfnote;
	      channel[c].inst = LE_WORD(&spfx[channel[c].spfx].instnr) & 0xfff;
            if (!INDEX_OK(inst,channel[c].inst)) { failed = true; return false; }
	      channel[c].fxdel = spfx[channel[c].spfx].duration;
	      if(spfx[channel[c].spfx].modlev != 0xff)
		channel[c].modvol = spfx[channel[c].spfx].modlev;
	      else
		channel[c].modvol = inst[channel[c].inst].data[7] & 63;
	    }

	    if (channel[c].ilevpuls != 0xff && cnt < 0x20 &&
		INDEX_OK(levpuls, channel[c].ilevpuls) &&
		INDEX_OK(inst, channel[c].inst)) {	// reset LevelPuls
	      channel[c].levpuls = channel[c].ilevpuls;
	      channel[c].fxdel = levpuls[channel[c].levpuls].duration;
	      channel[c].frameskip = inst[channel[c].inst].timer;
	      if(levpuls[channel[c].levpuls].level != 0xff)
		channel[c].modvol = levpuls[channel[c].levpuls].level;
	      else
		channel[c].modvol = inst[channel[c].inst].data[7] & 63;
	    }

	    channel[c].freq = notetable[note%12] + ((note/12) << 10);
	    if(cnt < 0x20)	// normal note
	      playnote(c);
	    else {			// tienote
	      setfreq(c);
	      cnt -= 0x20;	// make count proper
	    }
	    channel[c].rhcnt = cnt;
	  } else {	// note handling for v0
	    if(cnt < 2)	// unlocked note
	      note += channel[c].transpose;
	    channel[c].note = note;

	    channel[c].freq = notetable[note%12] + ((note/12) << 10);
	    if(cnt == 1)	// tienote
	      setfreq(c);
	    else			// normal note
	      playnote(c);
	  }
	  break;
	}
	continue;	// event is complete
      } else {		// effect event
	switch(fx) {
	case 6:		// Cut/Stop Voice
	  buf = channel[c].inst;
	  channel[c].inst = 0;
	  playnote(c);
	  channel[c].inst = buf;
	  channel[c].rhcnt = fxop;
	  continue;	// no note follows this event
	case 7:		// Vibrato
	  channel[c].vibspeed = fxop & 0xff;
	  channel[c].vibdepth = fxop >> 8;
	  channel[c].trigger = fxop >> 9;
	  channel[c].fxflag |= 1;
	  break;
	case 8:		// v0: Duration
	  if(!version)
	    channel[c].irhcnt = fxop;
	  break;
	case 9:		// New Level
	  channel[c].vol = fxop & 63;
	  if(channel[c].vol + channel[c].cvol < 63)	// apply channel volume
	    channel[c].vol += channel[c].cvol;
	  else
	    channel[c].vol = 63;
	  setvolume(c);
	  break;
	case 0xb:	// v4: Set SpFX
	  if(version == 4)
	    channel[c].ispfx = fxop;
	  break;
	case 0xc:	// Set Instrument
	  channel[c].ispfx = 0xffff;
	  channel[c].spfx = 0xffff;
	  channel[c].inst = fxop;
	  if (!INDEX_OK(inst, fxop)) {
	    channel[c].modvol = 0;
	    channel[c].levpuls = channel[c].ilevpuls = 0xff;
	    break;
	  }
	  channel[c].modvol = inst[fxop].data[7] & 63;
	  if(version < 3 && version && inst[fxop].tunelev)	// Set LevelPuls
	    channel[c].ilevpuls = inst[fxop].tunelev - 1;
	  else {
	    channel[c].ilevpuls = 0xff;
	    channel[c].levpuls = 0xff;
	  }
	  break;
	case 0xd:	// Slide up
	  channel[c].slide = fxop;
	  channel[c].fxflag |= 2;
	  break;
	case 0xe:	// Slide down
	  channel[c].slide = -fxop;
	  channel[c].fxflag |= 2;
	  break;
	}
	goto readseq;	// event is incomplete, note follows
      }
    }

  for(c=0;c<9;c++)
    if(channel[c].seqend)
      trackend++;
  if(trackend == 9)
    songend = 1;

  return !songend;
}

void Cd00Player::setvolume(unsigned char chan)
{
  unsigned char	op = op_table[chan];
  unsigned short	insnr = channel[chan].inst;
  if (!INDEX_OK(inst, insnr)) return;

  write(0x43 + op,(int)(63-((63-(inst[insnr].data[2] & 63))/63.0)*(63-channel[chan].vol)) +
	     (inst[insnr].data[2] & 192));
  if(inst[insnr].data[10] & 1)
    write(0x40 + op,(int)(63-((63-channel[chan].modvol)/63.0)*(63-channel[chan].vol)) +
	       (inst[insnr].data[7] & 192));
  else
    write(0x40 + op,channel[chan].modvol + (inst[insnr].data[7] & 192));
}

void Cd00Player::setfreq(unsigned char chan)
{
  unsigned short freq = channel[chan].freq;

  if (version == 4 &&	// v4: apply instrument finetune
      INDEX_OK(inst, channel[chan].inst))
    freq += inst[channel[chan].inst].tunelev;

  freq += channel[chan].slideval;
  write(0xa0 + chan, freq & 255);
  if(channel[chan].key)
    write(0xb0 + chan, ((freq >> 8) & 31) | 32);
  else
    write(0xb0 + chan, (freq >> 8) & 31);
}

void Cd00Player::setinst(unsigned char chan)
{
  unsigned char	op = op_table[chan];
  unsigned short	insnr = channel[chan].inst;
  if (!INDEX_OK(inst, insnr)) return;

  // set instrument data
  write(0x63 + op, inst[insnr].data[0]);
  write(0x83 + op, inst[insnr].data[1]);
  write(0x23 + op, inst[insnr].data[3]);
  write(0xe3 + op, inst[insnr].data[4]);
  write(0x60 + op, inst[insnr].data[5]);
  write(0x80 + op, inst[insnr].data[6]);
  write(0x20 + op, inst[insnr].data[8]);
  write(0xe0 + op, inst[insnr].data[9]);
  if(version)
    write(0xc0 + chan, inst[insnr].data[10]);
  else
    write(0xc0 + chan, (inst[insnr].data[10] << 1) + (inst[insnr].tunelev & 1));
}

void Cd00Player::playnote(unsigned char chan)
{
  // set misc vars & play
  write(0xb0 + chan, 0);	// stop old note
  setinst(chan);
  channel[chan].key = 1;
  setfreq(chan);
  setvolume(chan);
}

void Cd00Player::vibrato(unsigned char chan)
{
  if(!channel[chan].vibdepth)
    return;

  if(channel[chan].trigger)
    channel[chan].trigger--;
  else {
    channel[chan].trigger = channel[chan].vibdepth;
    channel[chan].vibspeed = -channel[chan].vibspeed;
  }
  channel[chan].freq += channel[chan].vibspeed;
  setfreq(chan);
}

extern "C" bool d00(log_t *l, track_info_t *info, const uint8_t *p, unsigned n, unsigned song)
{
    bool modern = n>=8 && !memcmp(p,"JCH\x26\x02\x66",6);
    if (modern && (p[7]&128)) {
        if (n<107) return false;
        n -= 107;
        p += 107;
        modern = false;
    }
    if (n<(modern ? 119u : 15u)) return false;
    unsigned version = modern ? p[7] : p[0];
    if (modern ? (version<2 || version>4 || p[6] || p[10]) : version>1) return false;
    unsigned speed = modern ? p[8] : version ? p[1] : 70;
    unsigned songs = modern ? p[9] : p[2];
    if (!speed || !songs || song>songs) return false;
    const uint8_t *header = p+(modern ? 107 : 3);
    unsigned table = le16(header), seq = le16(header+2), inst = le16(header+4), fx = le16(header+8);
    if (table+32*songs>n || seq+2>n || inst+16>n || fx>n) return false;
    if (info) {
        info->songs = songs;
        if (modern) {
            format_tag(info,"TITLE",TEXT_LEGACY,p+11,32);
            format_tag(info,"ARTIST",TEXT_LEGACY,p+43,32);
        }
    }
    Cd00Player player = {};
    player.log = l;
    player.version = version;
    player.filedata = p;
    player.filesize = n;
    player.seqptr = (const Word *)(p+seq);
    player.inst = (const Cd00Player::Sinsts *)(p+inst);
    if (version==4) player.spfx = (const Cd00Player::Sspfx *)(p+fx);
    if (version==1 || version==2) player.levpuls = (const Cd00Player::Slevpuls *)(p+fx);
    const uint8_t *tp = p+table+(song ? song-1 : 0)*32;
    for (unsigned i=0; i<9; ++i) {
        auto &ch = player.channel[i];
        unsigned at = le16(tp+2*i);
        if (at) {
            if (at+4>n) return false;
            ch.speed = le16(p+at);
            ch.order = (const Word *)(p+at+2);
        }
        ch.ispfx = ch.spfx = 65535;
        ch.ilevpuls = ch.levpuls = 255;
        ch.vol = ch.cvol = tp[18+i]&127;
    }
    put32(l->data+0x50,3579545);
    player.write(1,32);
    unsigned start = l->used;
    for (unsigned tick=0; tick<140000; ++tick) {
        bool more = player.update();
        if (player.failed || !elapse(l,1,1,speed)) return false;
        if (!more) {
            if (player.loop) put32(l->data+0x1c,start-0x1c);
            return tick>0;
        }
    }
    return false;
}
