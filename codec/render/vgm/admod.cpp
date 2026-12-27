// SPDX-License-Identifier: LGPL-2.1-or-later
/*
 * Adplug - Replayer for many OPL2/OPL3 audio file formats.
 * Copyright (C) 1999 - 2007 Simon Peter, <dn.tlp@gmx.net>, et al.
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
 * protrack.cpp - Generic Protracker Player
 *
 * NOTES:
 * This is a generic Protracker-based formats player. It offers all Protracker
 * features, plus a good set of extensions to be compatible to other Protracker
 * derivatives. It is derived from the former SA2 player. If you got a
 * Protracker-like format, this is most certainly the player you want to use.
 */

// Modified by Fliptune, 2026-12-26: bounded single-allocation tracks, byte reads and OPL capture.
#include <new>
#include <stdlib.h>
#include <assert.h>
extern "C" {
#ifndef _Static_assert
#define _Static_assert static_assert
#endif
#include "log.h"
}

static const unsigned char op_table[] = {0,1,2,8,9,10,16,17,18};

/*
 * Adplug - Replayer for many OPL2/OPL3 audio file formats.
 * Copyright (C) 1999 - 2007 Simon Peter, <dn.tlp@gmx.net>, et al.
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
 * sixdepack.cpp - Based on sixpack.c by Philip G. Gage, April 1991
 *
 */

class Sixdepak {
public:
    enum {
        COPYRANGES = 6,
        MINCOPY = 3,
        MAXCOPY = 255,
        CODESPERRANGE = MAXCOPY - MINCOPY + 1,
        ROOT = 1,
        TERMINATE = 256,
        FIRSTCODE = 257,
        MAXCHAR = FIRSTCODE + COPYRANGES * CODESPERRANGE - 1,
        SUCCMAX = MAXCHAR + 1,
        TWICEMAX = 2 * MAXCHAR + 1,
        MAXFREQ = 2000,
        MAXDISTANCE = 21839, // (1 << copybits(COPYRANGES-1)) - 1 + copymin(COPYRANGES-1)
        MAXSIZE = MAXDISTANCE + MAXCOPY,
        MAXBUF = 42 * 1024,
    };

    static size_t decode(const uint8_t *source, size_t srcbytes, unsigned char *dest, size_t dstbytes);

private:
    static unsigned short bitvalue(unsigned short bit);
    static unsigned short copybits(unsigned short range);
    static unsigned short copymin(unsigned short range);

    void inittree();
    void updatefreq(unsigned short a, unsigned short b);
    void updatemodel(unsigned short code);
    unsigned short inputcode(unsigned short bits);
    unsigned short uncompress();
    size_t do_decode();
    Sixdepak(const uint8_t *in, size_t isize, unsigned char *out, size_t osize);

    unsigned short ibitcount, ibitbuffer;
    unsigned short leftc[MAXCHAR + 1], rghtc[MAXCHAR + 1];
    unsigned short dad[TWICEMAX + 1], freq[TWICEMAX + 1];
    size_t ibufcount, input_size, output_size;
    const uint8_t *wdbuf;
    unsigned char *obuf;
};

unsigned short Sixdepak::bitvalue(unsigned short bit)
{
    assert(bit < copybits(COPYRANGES - 1));
    return 1 << bit;
}

unsigned short Sixdepak::copybits(unsigned short range)
{
    assert(range < COPYRANGES);
    return 2 * range + 4; // 4, 6, 8, 10, 12, 14
}

unsigned short Sixdepak::copymin(unsigned short range)
{
    assert(range < COPYRANGES);
    /*
    if (range > 0 )
        return bitvalue(copybits(range - 1)) + copymin(range - 1);
    else
        return 0;
    */
    static const unsigned short table[COPYRANGES] = {
        0, 16, 80, 336, 1360, 5456};
    return table[range];
}

void Sixdepak::inittree()
{
    unsigned short i;

    for (i = 2; i <= TWICEMAX; i++) {
        dad[i] = i / 2;
        freq[i] = 1;
    }

    for (i = 1; i <= MAXCHAR; i++) {
        leftc[i] = 2 * i;
        rghtc[i] = 2 * i + 1;
    }
}

void Sixdepak::updatefreq(unsigned short a, unsigned short b)
{
    for (;;) {
        freq[dad[a]] = freq[a] + freq[b];
        a = dad[a];

        if (a == ROOT)
            break;

        if (leftc[dad[a]] == a)
            b = rghtc[dad[a]];
        else
            b = leftc[dad[a]];
    }

    if (freq[ROOT] == MAXFREQ)
        for (a = 1; a <= TWICEMAX; a++)
            freq[a] >>= 1;
}

void Sixdepak::updatemodel(unsigned short code)
{
    unsigned short a = code + SUCCMAX, b, c, code1, code2;

    freq[a]++;
    if (dad[a] != ROOT) {
        code1 = dad[a];
        if (leftc[code1] == a)
            updatefreq(a, rghtc[code1]);
        else
            updatefreq(a, leftc[code1]);

        do {
            code2 = dad[code1];
            if (leftc[code2] == code1)
                b = rghtc[code2];
            else
                b = leftc[code2];

            if (freq[a] > freq[b]) {
                if (leftc[code2] == code1)
                    rghtc[code2] = a;
                else
                    leftc[code2] = a;

                if (leftc[code1] == a) {
                    leftc[code1] = b;
                    c = rghtc[code1];
                } else {
                    rghtc[code1] = b;
                    c = leftc[code1];
                }

                dad[b] = code1;
                dad[a] = code2;
                updatefreq(b, c);
                a = b;
            }

            a = dad[a];
            code1 = dad[a];
        } while (code1 != ROOT);
    }
}

unsigned short Sixdepak::inputcode(unsigned short bits)
{
    unsigned short i, code = 0;

    for (i = 1; i <= bits; i++) {
        if (!ibitcount) {
            if (ibufcount == input_size)
                return 0;
            ibitbuffer = le16(wdbuf+2*ibufcount);
            ibufcount++;
            ibitcount = 15;
        } else
            ibitcount--;

        if (ibitbuffer & 0x8000)
            code |= bitvalue(i - 1);
        ibitbuffer <<= 1;
    }

    return code;
}

unsigned short Sixdepak::uncompress()
{
    unsigned short a = 1;

    do {
        if (!ibitcount) {
            if (ibufcount == input_size)
                return TERMINATE;
            ibitbuffer = le16(wdbuf+2*ibufcount);
            ibufcount++;
            ibitcount = 15;
        } else
            ibitcount--;

        if (ibitbuffer & 0x8000)
            a = rghtc[a];
        else
            a = leftc[a];
        ibitbuffer <<= 1;
    } while (a <= MAXCHAR);

    a -= SUCCMAX;
    updatemodel(a);
    return a;
}

size_t Sixdepak::do_decode()
{
    size_t obufcount = ibufcount = 0;
    ibitcount = 0;
    ibitbuffer = 0;

    inittree();

    for (;;) {
        unsigned short c = uncompress();

        if (c == TERMINATE) {
            return obufcount;
        } else if (c < 256) {
            if (obufcount == output_size)
                return output_size;

            obuf[obufcount++] = (unsigned char)c;
        } else {
            unsigned short t = c - FIRSTCODE,
                           index = t / CODESPERRANGE,
                           len = t + MINCOPY - index * CODESPERRANGE,
                           dist = inputcode(copybits(index)) + copymin(index) + len;

            for (int i = 0; i < len; i++) {
                if (obufcount == output_size)
                    return output_size;

                obuf[obufcount] = dist > obufcount ? 0 : obuf[obufcount - dist];
                obufcount++;
            }
        }
    }
}

Sixdepak::Sixdepak(
    const uint8_t *in, size_t isize, unsigned char *out, size_t osize) : input_size(isize), output_size(osize), wdbuf(in), obuf(out)
{
}

size_t Sixdepak::decode(
    const uint8_t *source, size_t srcbytes,
    unsigned char *dest, size_t dstbytes)
{
    if (srcbytes < 2 || srcbytes > MAXBUF - 4096 /*why?*/ || dstbytes < 1)
        return 0;
    // There is no real reason to enforce upper bounds, but removing
    // the checks changes behaviour for non-compliant inputs.
    if (dstbytes > MAXBUF)
        dstbytes = MAXBUF;

    // The constructor wants input size in words, not bytes.
    void *mem = calloc(1,sizeof(Sixdepak));
    if (!mem) return 0;
    Sixdepak *decoder = new(mem) Sixdepak(source, srcbytes / 2, dest, dstbytes);

    size_t out_size = decoder->do_decode();

    decoder->~Sixdepak();
    free(mem);
    return out_size;
}

struct CmodPlayer {
  log_t *log;
  bool failed;
  void write(unsigned reg, unsigned val) {
    if (!failed && !emit(log,(flags&Opl3) ? 0x5e + curchip : 90,reg,val)) failed = true;
  }
  void setchip(unsigned chip) { curchip = chip; }
  bool update();
  void rewind(int);
  bool load(const uint8_t *p, unsigned n, track_info_t *info);
  bool run();
  bool allocate(unsigned patterns, unsigned channels, unsigned lines);
  unsigned short mapping[576];
  bool mapped;
  bool mad;
  bool a2;
  enum Flags {
    Standard = 0,
    Decimal = 1 << 0,
    Faust = 1 << 1,
    NoKeyOn = 1 << 2,
    Opl3 = 1 << 3,
    Tremolo = 1 << 4,
    Vibrato = 1 << 5,
    Percussion = 1 << 6
  };

  struct Instrument {
    unsigned char data[11],arpstart,arpspeed,arppos,arpspdcnt,misc;
    signed char slide;
  } inst[256];

  struct Tracks {
    unsigned char note,command,inst,param2,param1;
  } *tracks;

  unsigned char order[256], initspeed;
  unsigned short tempo,  bpm, nop;
  unsigned long length, restartpos, activechan;
  int flags, curchip;

  struct Channel {
    unsigned short freq,nextfreq;
    unsigned char oct,vol1,vol2,inst,fx,info1,info2,key,nextoct,
      note,portainfo,vibinfo1,vibinfo2,arppos,arpspdcnt;
    signed char trigger;
  } channel[18];

  static const unsigned short sa2_notetable[12];
  static const unsigned char vibratotab[32];

  unsigned char speed, del, songend, regbd;
  unsigned short rows, notetable[12];
  unsigned long rw, ord, nrows, npats, nchans;

  void setvolume(unsigned char chan);
  void setvolume_alt(unsigned char chan);
  void setfreq(unsigned char chan);
  void playnote(unsigned char chan);
  void setnote(unsigned char chan, int note);
  void slide_down(unsigned char chan, int amount);
  void slide_up(unsigned char chan, int amount);
  void tone_portamento(unsigned char chan, unsigned char info);
  void vibrato(unsigned char chan, unsigned char speed, unsigned char depth);
  void vol_up(unsigned char chan, int amount);
  void vol_down(unsigned char chan, int amount);
  void vol_up_alt(unsigned char chan, int amount);
  void vol_down_alt(unsigned char chan, int amount);

  void dealloc_patterns();
  bool resolve_order();
  unsigned char set_opl_chip(unsigned char chan);
};

#define JUMPMARKER	0x80	// Orderlist jump marker

// SA2 compatible adlib note table
const unsigned short CmodPlayer::sa2_notetable[12] =
  {340,363,385,408,432,458,485,514,544,577,611,647};

// SA2 compatible vibrato rate table
const unsigned char CmodPlayer::vibratotab[32] =
  {1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,16,15,14,13,12,11,10,9,8,7,6,5,4,3,2,1};

bool CmodPlayer::update()
{
  unsigned char		pattbreak=0, donote, pattnr, chan, oplchan, info1,
    info2, info, pattern_delay;
  unsigned short	track;
  unsigned long		row;

  if(!speed)		// song full stop
    return false;

  // effect handling (timer dependent)
  for(chan = 0; chan < nchans; chan++) {
    oplchan = set_opl_chip(chan);

    info1 = channel[chan].info1;
    info2 = channel[chan].info2;
    if(flags & Decimal)
      info = channel[chan].info1 * 10 + channel[chan].info2;
    else
      info = (channel[chan].info1 << 4) + channel[chan].info2;
    switch(channel[chan].fx) {
    case 0:	if(info) {	// arpeggio
      if(channel[chan].trigger < 2)
	channel[chan].trigger++;
      else
	channel[chan].trigger = 0;
      switch(channel[chan].trigger) {
      case 0: setnote(chan,channel[chan].note); break;
      case 1: setnote(chan,channel[chan].note + info1); break;
      case 2: setnote(chan,channel[chan].note + info2);
      }
      setfreq(chan);
    }
      break;
    case 1: slide_up(chan,info); setfreq(chan); break;	// slide up
    case 2: slide_down(chan,info); setfreq(chan); break;	// slide down
    case 3: tone_portamento(chan,channel[chan].portainfo); break;	// tone portamento
    case 4: vibrato(chan,channel[chan].vibinfo1,channel[chan].vibinfo2); break;	// vibrato
    case 5:	// tone portamento & volume slide
    case 6: if(channel[chan].fx == 5)		// vibrato & volume slide
      tone_portamento(chan,channel[chan].portainfo);
    else
      vibrato(chan,channel[chan].vibinfo1,channel[chan].vibinfo2);
    case 10:
      if(del % 4)	// SA2 volume slide
        break;
      if(info1)
	vol_up(chan,info1);
      else
	vol_down(chan,info2);
      setvolume(chan);
      break;
    case 14:
      if(info1 == 3)	// retrig note
        if(!(del % (info2+1)))
          playnote(chan);
      break;
    case 16:
      if(del % 4)	// AMD volume slide
        break;
      if(info1)
	vol_up_alt(chan,info1);
      else
	vol_down_alt(chan,info2);
      setvolume(chan);
      break;
    case 20:			// RAD volume slide
      if(info < 50)
	vol_down_alt(chan,info);
      else
	vol_up_alt(chan,info - 50);
      setvolume(chan);
      break;
    case 26: 			// volume slide
      if(info1)
	vol_up(chan,info1);
      else
	vol_down(chan,info2);
      setvolume(chan);
      break;
    case 28:
      if (info1) {
	slide_up(chan,1); channel[chan].info1--;
      }
      if (info2) {
	slide_down(chan,1); channel[chan].info2--;
      }
      setfreq(chan);
      break;
    }
  }

  if(del) {		// speed compensation
    del--;
    return !songend;
  }

  // arrangement handling
  if(!resolve_order()) return !songend;
  pattnr = order[ord];
  if(rw >= nrows || pattnr >= npats) {	// order references a pattern that was never allocated
    songend = 1;
    return false;
  }


  // play row
  pattern_delay = 0;
  row = rw;
  for(chan = 0; chan < nchans; chan++) {
    oplchan = set_opl_chip(chan);

    if(!((activechan >> (31 - chan)) & 1)) {	// channel active?
      continue;
    }
    track = pattnr*nchans+chan;
    if (mapped) track = mapping[track];
    donote = 0;
    if(tracks[track*nrows+row].inst) {
      channel[chan].inst = tracks[track*nrows+row].inst - 1;
      if (!(flags & Faust)) {
	channel[chan].vol1 = 63 - (inst[channel[chan].inst].data[10] & 63);
	channel[chan].vol2 = 63 - (inst[channel[chan].inst].data[9] & 63);
	setvolume(chan);
      }
    }

    if(tracks[track*nrows+row].note && tracks[track*nrows+row].command != 3) {	// no tone portamento
      channel[chan].note = tracks[track*nrows+row].note;
      setnote(chan,tracks[track*nrows+row].note);
      channel[chan].nextfreq = channel[chan].freq;
      channel[chan].nextoct = channel[chan].oct;
      channel[chan].arppos = inst[channel[chan].inst].arpstart;
      channel[chan].arpspdcnt = 0;
      if(tracks[track*nrows+row].note != 127)	// handle key off
	donote = 1;
    }
    channel[chan].fx = tracks[track*nrows+row].command;
    channel[chan].info1 = tracks[track*nrows+row].param1;
    channel[chan].info2 = tracks[track*nrows+row].param2;

    if(donote)
      playnote(chan);

    // command handling (row dependent)
    info1 = channel[chan].info1;
    info2 = channel[chan].info2;
    if(flags & Decimal)
      info = channel[chan].info1 * 10 + channel[chan].info2;
    else
      info = (channel[chan].info1 << 4) + channel[chan].info2;
    switch(channel[chan].fx) {
    case 3: // tone portamento
      if(tracks[track*nrows+row].note) {
	if(tracks[track*nrows+row].note < 13)
	  channel[chan].nextfreq = notetable[tracks[track*nrows+row].note - 1];
	else
	  if(tracks[track*nrows+row].note % 12 > 0)
	    channel[chan].nextfreq = notetable[(tracks[track*nrows+row].note % 12) - 1];
	  else
	    channel[chan].nextfreq = notetable[11];
	channel[chan].nextoct = (tracks[track*nrows+row].note - 1) / 12;
	if(tracks[track*nrows+row].note == 127) {	// handle key off
	  channel[chan].nextfreq = channel[chan].freq;
	  channel[chan].nextoct = channel[chan].oct;
	}
      }
      if(info)	// remember vars
	channel[chan].portainfo = info;
      break;

    case 4: // vibrato (remember vars)
      if(info) {
	channel[chan].vibinfo1 = info1;
	channel[chan].vibinfo2 = info2;
      }
      break;

    case 7: tempo = info; break;	// set tempo

    case 8: channel[chan].key = 0; setfreq(chan); break;	// release sustaining note

    case 9: // set carrier/modulator volume
      if(info1)
	channel[chan].vol1 = info1 * 7;
      else
	channel[chan].vol2 = info2 * 7;
      setvolume(chan);
      break;

    case 11: // position jump
      pattbreak = 1;
      rw = 0;
      if (info <= ord) songend = 1;
      ord = info;
      break;

    case 12: // set volume
      channel[chan].vol1 = info;
      channel[chan].vol2 = info;
      if(channel[chan].vol1 > 63)
	channel[chan].vol1 = 63;
      if(channel[chan].vol2 > 63)
	channel[chan].vol2 = 63;
      setvolume(chan);
      break;

    case 13: // pattern break
      if (!pattbreak) {
        pattbreak = 1;
        rw = info < nrows ? info : 0;
        ord++;
      }
      break;

    case 14: // extended command
      switch(info1) {
      case 0: // define cell-tremolo
	if(info2)
	  regbd |= 128;
	else
	  regbd &= 127;
	write(0xbd,regbd);
	break;

      case 1: // define cell-vibrato
	if(info2)
	  regbd |= 64;
	else
	  regbd &= 191;
	write(0xbd,regbd);
	break;

      case 4: // increase volume fine
	vol_up_alt(chan,info2);
	setvolume(chan);
	break;

      case 5: // decrease volume fine
	vol_down_alt(chan,info2);
	setvolume(chan);
	break;

      case 6: // manual slide up
	slide_up(chan,info2);
	setfreq(chan);
	break;

      case 7: // manual slide down
	slide_down(chan,info2);
	setfreq(chan);
	break;

      case 8: // pattern delay (rows)
	pattern_delay = info2 * speed;
	break;
      }
      break;

    case 15: // SA2 set speed
      if(info <= 0x1f)
	speed = info;
      if(info >= 0x32)
	tempo = info;
      if(!info)
	songend = 1;
      break;

    case 17: // alternate set volume
      channel[chan].vol1 = info;
      if(channel[chan].vol1 > 63)
	channel[chan].vol1 = 63;
      if(inst[channel[chan].inst].data[0] & 1) {
	channel[chan].vol2 = info;
	if(channel[chan].vol2 > 63)
	  channel[chan].vol2 = 63;
      }

      setvolume(chan);
      break;

    case 18: // AMD set speed
      if(info <= 31 && info > 0)
	speed = info;
      if(info > 31 || !info)
	tempo = info;
      break;

    case 19: // RAD/A2M set speed
      speed = (info ? info : info + 1);
      break;

    case 21: // set modulator volume
      if(info <= 63)
	channel[chan].vol2 = info;
      else
	channel[chan].vol2 = 63;
      setvolume(chan);
      break;

    case 22: // set carrier volume
      if(info <= 63)
	channel[chan].vol1 = info;
      else
	channel[chan].vol1 = 63;
      setvolume(chan);
      break;

    case 23: // fine frequency slide up
      slide_up(chan,info);
      setfreq(chan);
      break;

    case 24: // fine frequency slide down
      slide_down(chan,info);
      setfreq(chan);
      break;

    case 25: // set carrier/modulator waveform
      if(info1 != 0x0f)
	write(0xe3 + op_table[oplchan],info1);
      if(info2 != 0x0f)
	write(0xe0 + op_table[oplchan],info2);
      break;

    case 27: // set chip tremolo/vibrato
      if(info1)
	regbd |= 128;
      else
	regbd &= 127;
      if(info2)
	regbd |= 64;
      else
	regbd &= 191;
      write(0xbd,regbd);
      break;

    case 29: // pattern delay (frames)
      pattern_delay = info;
      break;
    }
  }

  // speed compensation
  del = speed - 1 + pattern_delay;

  if(!pattbreak) {	// next row (only if no manual advance)
    rw++;
    if(rw >= nrows) {
      rw = 0;
      ord++;
    }
  }

  resolve_order();	// so we can report songend right away
  return !songend;
}

unsigned char CmodPlayer::set_opl_chip(unsigned char chan)
  /*
   * Sets OPL chip according to channel number. Channels 0-8 are on first chip,
   * channels 9-17 are on second chip. Returns corresponding OPL channel
   * number.
   */
{
  int newchip = chan < 9 ? 0 : 1;

  if(newchip != curchip) {
    setchip(newchip);
    curchip = newchip;
  }

  return chan % 9;
}

bool CmodPlayer::resolve_order()
  /*
   * Resolves current orderlist entry, checking for jumps and loops.
   *
   * Returns true on correct processing, false if immediate recursive loop
   * has been detected.
   */
{
  if(ord < length) {
    unsigned jumps = 0;
    while(order[ord] >= JUMPMARKER) {	// jump to order
      unsigned long neword = order[ord] - JUMPMARKER;

      if(neword <= ord) songend = 1;
      if(neword>=length || ++jumps>length) { failed = true; return false; }
      if(neword == ord) return false;
      ord = neword;
    }
  } else {
    songend = 1;
    ord = restartpos;
  }

  return true;
}

void CmodPlayer::rewind(int subsong)
{
  unsigned long i;

  // Reset playing variables
  songend = del = ord = rw = regbd = 0;
  tempo = bpm; speed = initspeed;

  // Reset channel data
  memset(channel,0,sizeof(Channel)*nchans);

  // Compute number of patterns, if needed
  if(!nop)
    for(i=0;i<length;i++)
      nop = (order[i] > nop ? order[i] : nop);

  		// Reset OPL chip
  write(1, 32);	// Go to ym3812 mode

  // Enable OPL3 extensions if flagged
  if(flags & Opl3) {
    setchip(1);
    write(1, 32);
    write(5, 1);
    setchip(0);
  }

  // Enable tremolo/vibrato depth if flagged
  if(flags & Tremolo) regbd |= 128;
  if(flags & Vibrato) regbd |= 64;
  if(regbd) write(0xbd, regbd);
}

void CmodPlayer::setvolume(unsigned char chan)
{
  unsigned char oplchan = set_opl_chip(chan);

  if(flags & Faust)
    setvolume_alt(chan);
  else {
    write(0x40 + op_table[oplchan], 63-channel[chan].vol2 + (inst[channel[chan].inst].data[9] & 192));
    write(0x43 + op_table[oplchan], 63-channel[chan].vol1 + (inst[channel[chan].inst].data[10] & 192));
  }
}

void CmodPlayer::setvolume_alt(unsigned char chan)
{
  unsigned char oplchan = set_opl_chip(chan);
  unsigned char ivol2 = inst[channel[chan].inst].data[9] & 63;
  unsigned char ivol1 = inst[channel[chan].inst].data[10] & 63;

  write(0x40 + op_table[oplchan], (((63 - (channel[chan].vol2 & 63)) + ivol2) >> 1) + (inst[channel[chan].inst].data[9] & 192));
  write(0x43 + op_table[oplchan], (((63 - (channel[chan].vol1 & 63)) + ivol1) >> 1) + (inst[channel[chan].inst].data[10] & 192));
}

void CmodPlayer::setfreq(unsigned char chan)
{
  unsigned char oplchan = set_opl_chip(chan);

  write(0xa0 + oplchan, channel[chan].freq & 255);
  if(channel[chan].key)
    write(0xb0 + oplchan, (((channel[chan].freq & 768) >> 8) + (channel[chan].oct << 2)) | 32);
  else
    write(0xb0 + oplchan, ((channel[chan].freq & 768) >> 8) + (channel[chan].oct << 2));
}

void CmodPlayer::playnote(unsigned char chan)
{
  unsigned char oplchan = set_opl_chip(chan);
  unsigned char op = op_table[oplchan], insnr = channel[chan].inst;

  if(!(flags & NoKeyOn))
    write(0xb0 + oplchan, 0);	// stop old note

  // set instrument data
  write(0x20 + op, inst[insnr].data[1]);
  write(0x23 + op, inst[insnr].data[2]);
  write(0x60 + op, inst[insnr].data[3]);
  write(0x63 + op, inst[insnr].data[4]);
  write(0x80 + op, inst[insnr].data[5]);
  write(0x83 + op, inst[insnr].data[6]);
  write(0xe0 + op, inst[insnr].data[7]);
  write(0xe3 + op, inst[insnr].data[8]);
  write(0xc0 + oplchan, inst[insnr].data[0]);
  write(0xbd, inst[insnr].misc);	// set misc. register

  // set frequency, volume & play
  channel[chan].key = 1;
  setfreq(chan);

  if (flags & Faust) {
    channel[chan].vol2 = 63;
    channel[chan].vol1 = 63;
  }
  setvolume(chan);
}

void CmodPlayer::setnote(unsigned char chan, int note)
{
  if(note == 127) {	// key off
    channel[chan].key = 0;
    setfreq(chan);
    return;
  }
  if(note > 96) note = 96;
  else if (note < 1) note = 1;

  channel[chan].freq = notetable[(note - 1) % 12];
  channel[chan].oct = (note - 1) / 12;
  channel[chan].freq += inst[channel[chan].inst].slide;	// apply pre-slide
}

void CmodPlayer::slide_down(unsigned char chan, int amount)
{
  channel[chan].freq -= amount;
  if(channel[chan].freq <= 342) {
    if(channel[chan].oct) {
      channel[chan].oct--;
      channel[chan].freq <<= 1;
    } else
      channel[chan].freq = 342;
  }
}

void CmodPlayer::slide_up(unsigned char chan, int amount)
{
  channel[chan].freq += amount;
  if(channel[chan].freq >= 686) {
    if(channel[chan].oct < 7) {
      channel[chan].oct++;
      channel[chan].freq >>= 1;
    } else
      channel[chan].freq = 686;
  }
}

void CmodPlayer::tone_portamento(unsigned char chan, unsigned char info)
{
  if(channel[chan].freq + (channel[chan].oct << 10) < channel[chan].nextfreq +
     (channel[chan].nextoct << 10)) {
    slide_up(chan,info);
    if(channel[chan].freq + (channel[chan].oct << 10) > channel[chan].nextfreq +
       (channel[chan].nextoct << 10)) {
      channel[chan].freq = channel[chan].nextfreq;
      channel[chan].oct = channel[chan].nextoct;
    }
  }
  if(channel[chan].freq + (channel[chan].oct << 10) > channel[chan].nextfreq +
     (channel[chan].nextoct << 10)) {
    slide_down(chan,info);
    if(channel[chan].freq + (channel[chan].oct << 10) < channel[chan].nextfreq +
       (channel[chan].nextoct << 10)) {
      channel[chan].freq = channel[chan].nextfreq;
      channel[chan].oct = channel[chan].nextoct;
    }
  }
  setfreq(chan);
}

void CmodPlayer::vibrato(unsigned char chan, unsigned char speed, unsigned char depth)
{
  int i;

  if(!speed || !depth)
    return;

  if(depth > 14)
    depth = 14;

  for(i=0;i<speed;i++) {
    channel[chan].trigger++;
    if(channel[chan].trigger >= 64)
      channel[chan].trigger -= 64;
    if(channel[chan].trigger >= 16 && channel[chan].trigger < 48)
      slide_down(chan,vibratotab[channel[chan].trigger - 16] / (16-depth));
    if(channel[chan].trigger < 16)
      slide_up(chan,vibratotab[channel[chan].trigger + 16] / (16-depth));
    if(channel[chan].trigger >= 48)
      slide_up(chan,vibratotab[channel[chan].trigger - 48] / (16-depth));
  }
  setfreq(chan);
}

void CmodPlayer::vol_up(unsigned char chan, int amount)
{
  if(channel[chan].vol1 + amount < 63)
    channel[chan].vol1 += amount;
  else
    channel[chan].vol1 = 63;

  if(channel[chan].vol2 + amount < 63)
    channel[chan].vol2 += amount;
  else
    channel[chan].vol2 = 63;
}

void CmodPlayer::vol_down(unsigned char chan, int amount)
{
  if(channel[chan].vol1 - amount > 0)
    channel[chan].vol1 -= amount;
  else
    channel[chan].vol1 = 0;

  if(channel[chan].vol2 - amount > 0)
    channel[chan].vol2 -= amount;
  else
    channel[chan].vol2 = 0;
}

void CmodPlayer::vol_up_alt(unsigned char chan, int amount)
{
  if(channel[chan].vol1 + amount < 63)
    channel[chan].vol1 += amount;
  else
    channel[chan].vol1 = 63;
  if(inst[channel[chan].inst].data[0] & 1) {
    if(channel[chan].vol2 + amount < 63)
      channel[chan].vol2 += amount;
    else
      channel[chan].vol2 = 63;
  }
}

void CmodPlayer::vol_down_alt(unsigned char chan, int amount)
{
  if(channel[chan].vol1 - amount > 0)
    channel[chan].vol1 -= amount;
  else
    channel[chan].vol1 = 0;
  if(inst[channel[chan].inst].data[0] & 1) {
    if(channel[chan].vol2 - amount > 0)
      channel[chan].vol2 -= amount;
    else
      channel[chan].vol2 = 0;
  }
}

bool CmodPlayer::allocate(unsigned patterns, unsigned channels, unsigned lines)
{
  if (!patterns || patterns>255) return false;
  nchans = channels;
  nrows = lines;
  npats = nop = patterns;
  activechan = 0xffffffff;
  memcpy(notetable,sa2_notetable,sizeof(notetable));
  tracks = (Tracks *)calloc(patterns*channels*lines,sizeof(Tracks));
  return tracks!=nullptr;
}

bool CmodPlayer::load(const uint8_t *p, unsigned n, track_info_t *info)
{
  static const uint8_t fm[] = {1,2,9,10,3,4,5,6,7,8,0};
  if (n>=1072 && (!memcmp(p+1062,"<o\xefQU\xeeRoR",9) || !memcmp(p+1062,"MaDoKaN96",9))) {
    format_tag(info,"TITLE",TEXT_LEGACY,p,24);
    format_tag(info,"ARTIST",TEXT_LEGACY,p+24,24);
    length = p[932];
    unsigned pats = p[933]+1;
    if (!length || length>128 || pats>64 || !allocate(64,9,64)) return false;
    bpm = 50;
    initspeed = 6;
    flags = Decimal;
    memcpy(order,p+934,128);
    static const uint8_t index[] = {1,9,3,5,7,2,10,4,6,8,0};
    for (unsigned i=0; i<26; ++i)
      for (unsigned j=0; j<11; ++j) inst[i].data[index[j]] = p[71+34*i+j];
    unsigned at = 1072;
    bool packed = p[1071]!=16;
    if (packed && n<at+18*pats+2) return false;
    unsigned count = pats*9;
    if (packed) {
      for (unsigned i=0; i<count; ++i) {
        unsigned k = le16(p+at);
        if (k>=576) return false;
        mapping[i] = k;
        at += 2;
      }
      count = le16(p+at);
      at += 2;
      if (count>576) return false;
      mapped = true;
    }
    for (unsigned i=0; i<count; ++i) {
      if (n-at<2) return false;
      unsigned track = packed ? le16(p+at) : i;
      if (track>=576) return false;
      if (packed) at += 2;
      for (unsigned j=0; j<64;) {
        if (at>=n) return false;
        unsigned v = p[at++];
        if (packed && (v&128)) {
          if (!(v&127)) return false;
          j += v&127;
          continue;
        }
        if (n-at<2) return false;
        unsigned a = p[at++], b = p[at++];
        unsigned linear = i*64+j;
        Tracks &t = packed ? tracks[track*64+j] :
            tracks[(linear/576*9+linear%9)*64+linear/9%64];
        t.inst = (a>>4)+16*(b&1);
        t.note = (b>>4) ? ((b>>1)&7)*12+(b>>4) : 0;
        static const uint8_t fx[16] = {0,1,2,9,17,11,13,18,3,14};
        t.command = fx[a&15];
        v &= 127;
        if (t.command==17) {
          static const unsigned char convvol[64] = {
	  0x00, 0x00, 0x00, 0x01, 0x01, 0x02, 0x02, 0x03,
	  0x03, 0x04, 0x04, 0x05, 0x05, 0x06, 0x06, 0x07,
	  0x07, 0x08, 0x09, 0x09, 0x0a, 0x0a, 0x0b, 0x0c,
	  0x0c, 0x0d, 0x0e, 0x0e, 0x0f, 0x10, 0x10, 0x11,
	  0x12, 0x13, 0x14, 0x14, 0x15, 0x16, 0x17, 0x18,
	  0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f, 0x21,
	  0x22, 0x23, 0x25, 0x26, 0x28, 0x29, 0x2b, 0x2d,
	  0x2e, 0x30, 0x32, 0x35, 0x37, 0x3a, 0x3c, 0x3f
	};
          v = v<64 ? convvol[v] : 63;
        }
        t.param1 = v/10;
        t.param2 = v%10;
        if (t.command==14 && (t.param1==2 || t.param1==3)) {
          t.command = 10;
          if (t.param1==2) { t.param1 = t.param2; t.param2 = 0; }
          else t.param1 = 0;
        }
        ++j;
      }
    }
    npats = pats;
    return true;
  }
  if (n>=188 && !memcmp(p,"MAD+",4)) {
    mad = true;
    length = p[185];
    bpm = p[187];
    initspeed = 1;
    if (!length || n<188+288u*p[186]+length || !allocate(p[186],9,32)) return false;
    for (unsigned i=0; i<9; ++i)
      for (unsigned j=0; j<10; ++j) inst[i].data[fm[j^1]] = p[12+20*i+j];
    memcpy(order,p+188+288*npats,length);
    for (unsigned i=0; i<length; i++) if (--order[i]>=npats) return false;
    for (unsigned i=0; i<npats*288; ++i) {
      unsigned event = p[188+i];
      Tracks &t = tracks[(i/288*9+i%9)*32+i/9%32];
      if (event<=96) t.note = event;
      if (event==255) t.command = 8;
      if (event==254) t.command = 13;
    }
    return true;
  }
  if (n>=905 && !memcmp(p,"DFM\x1a",4)) {
    if (p[4]>1 || p[6]>32 || p[904]>64 || !allocate(p[904],9,64)) return false;
    format_tag(info,"TITLE",TEXT_LEGACY,p+7,p[6]);
    bpm = 125;
    initspeed = p[39];
    for (unsigned i=0; i<32; ++i)
      for (unsigned j=0; j<11; ++j) inst[i].data[fm[j]] = p[424+11*i+j];
    memcpy(order,p+776,128);
    while (length<128 && order[length]!=128) ++length;
    unsigned at = 905;
    for (unsigned i=0; i<npats; ++i) {
      if (at>=n || p[at]>=npats) return false;
      unsigned pat = p[at++];
      for (unsigned j=0; j<576; ++j) {
        if (at>=n) return false;
        unsigned k = p[at++];
        Tracks &t = tracks[(pat*9+j%9)*64+j/9];
        t.note = (k&15)==15 ? 127 : ((k>>4)&7)*12+(k&15);
        if (!(k&128)) continue;
        if (at>=n) return false;
        unsigned fx = p[at++];
        static const uint8_t conv[] = {255,255,17,19,23,24,255,13};
        if ((fx>>5)==1) t.inst = 1+(fx&31);
        else {
          t.command = conv[fx>>5];
          unsigned v = t.command==17 ? 63-2*(fx&31) : fx&31;
          t.param1 = v>>4;
          t.param2 = v&15;
        }
      }
    }
    return length!=0;
  }
  if (n<34 || memcmp(p,"_A2module_",10)) return false;
  a2 = true;
  unsigned version = p[14], count = p[15];
  if ((version!=1 && version!=4 && version!=5 && version!=8) || count>64) return false;
  bool newer = version>=5, packed = version==1 || version==5;
  unsigned per = newer ? 8 : 16, at = newer ? 34 : 26;
  if (!allocate(count,newer ? 18 : 9,64)) return false;
  length = 128;
  unsigned blocks = (count+per-1)/per;
  uint8_t *scratch = packed ? (uint8_t *)malloc(36864) : nullptr;
  if (packed && !scratch) return false;
  bool ok = true;
  for (unsigned block=0; block<=blocks; ++block) {
    unsigned size = le16(p+16+2*block), base = block ? (block-1)*per : 0;
    unsigned pats = count-base<per ? count-base : per;
    unsigned need = block ? pats*64*nchans*4 : 11716+newer;
    if (size>n-at) { ok = false; break; }
    const uint8_t *src = p+at;
    at += size;
    if (packed) {
      size = Sixdepak::decode(src,size,scratch,need);
      src = scratch;
    }
    if (size<need) { ok = false; break; }
    if (!block) {
      if (src[0]<=42) format_tag(info,"TITLE",TEXT_LEGACY,src+1,src[0]);
      if (src[43]<=42) format_tag(info,"ARTIST",TEXT_LEGACY,src+44,src[43]);
      src += 8336;
      for (unsigned i=0; i<250; ++i,src+=13) {
        for (unsigned j=0; j<11; ++j) inst[i].data[fm[j]] = src[j];
        if (newer) inst[i].data[0] |= src[11] ? (src[11]&3)<<4 : 48;
        else inst[i].misc = src[11];
        inst[i].slide = src[12];
      }
      memcpy(order,src,128);
      bpm = src[128];
      initspeed = src[129];
      if (newer) flags = Opl3 | ((src[130]&8) ? Tremolo : 0) | ((src[130]&16) ? Vibrato : 0);
      continue;
    }
  static const unsigned char convfx[16] = {
	0, 1, 2, 23, 24, 3, 5, 4, 6, 9, 17, 13, 11, 19, 7, 14
  };
  static const unsigned char convinf1[16] = {
	0, 1, 2, 6, 7, 8, 9, 4, 5, 3, 10, 11, 12, 13, 14, 15
  };
  static const unsigned char newconvfx[] = {
	0, 1, 2, 3, 4, 5, 6, 23, 24, 21, 10, 11, 17, 13, 7, 19,
	255, 255, 22, 25, 255, 15, 255, 255, 255, 255, 255,
	255, 255, 255, 255, 255, 255, 255, 255, 14, 255
  };


    for (unsigned i=0; i<pats; i++)
      for (unsigned ch=0; ch<nchans; ch++)
        for (unsigned row=0; row<64; row++) {
          const uint8_t *o = src+4*(i*64*nchans+(newer ? ch*64+row : row*nchans+ch));
          Tracks *track = tracks+((base+i)*nchans+ch)*64+row;
          track->note = o[0]==255 ? 127 : o[0];
          track->inst = o[1]<=250 ? o[1] : 0;
          track->param1 = o[3]>>4;
          track->param2 = o[3]&15;
          if (newer) {
            track->command = o[2]<sizeof(newconvfx) ? newconvfx[o[2]] : 255;
            if (o[2]==36 && track->param1<2) {
              track->command = track->param1 ? 14 : 29;
              track->param1 *= 8;
            }
          } else {
            track->command = o[2]<16 ? convfx[o[2]] : 255;
	  if (track->command == 14) {
	    track->param1 = convinf1[track->param1];
	    switch(track->param1) {
	    case 2: // convert define waveform
	      track->command = 25;
	      track->param1 = track->param2;
	      track->param2 = 0xf;
	      break;

	    case 8: // convert volume slide up
	      track->command = 26;
	      track->param1 = track->param2;
	      track->param2 = 0;
	      break;

	    case 9: // convert volume slide down
	      track->command = 26;
	      track->param1 = 0;
	      break;

	    case 15: // convert key-off
	      if(!track->param2) {
		track->command = 8;
		track->param1 = 0;
		// param2 is already zero
	      }
	      break;
	    }
	  }
	}

        }
  }
  free(scratch);
  return ok;
}

bool CmodPlayer::run()
{
  if (!bpm || !initspeed || order[0]>=npats) return false;
  if (flags&Opl3) put32(log->data+0x5c,14318180);
  else put32(log->data+0x50,3579545);
  rewind(0);
  if (mad) for (unsigned i=0; i<9; ++i) {
    channel[i].inst = i;
    channel[i].vol1 = 63-(inst[i].data[10]&63);
    channel[i].vol2 = 63-(inst[i].data[9]&63);
  }
  uint32_t offsets[256] = {};
  for (unsigned tick=0; tick<360000; tick++) {
    if (ord>=length) return false;
    if (!offsets[ord]) offsets[ord] = log->used;
    unsigned oldtempo = tempo;
    bool more = update();
    if (failed || (!tempo && !(flags&Decimal))) return false;
    if (tempo!=oldtempo) log->fraction = 0;
    if (!elapse(log,1,10,(!tempo || (a2 && tempo==18)) ? 182 : 10*tempo)) return false;
    if (!more) {
      if (speed && ord<length && offsets[ord]) put32(log->data+0x1c,offsets[ord]-0x1c);
      return true;
    }
  }
  return false;
}

extern "C" bool admod(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
  void *mem = calloc(1,sizeof(CmodPlayer));
  if (!mem) return false;
  CmodPlayer *player = new(mem) CmodPlayer();
  player->log = l;
  bool ok = player->load(p,n,info) && player->run();
  free(player->tracks);
  player->~CmodPlayer();
  free(mem);
  return ok;
}
