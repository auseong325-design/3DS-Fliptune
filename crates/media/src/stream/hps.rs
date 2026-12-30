// SPDX-License-Identifier: MIT
//! HALPST blocks carry their own lengths, DSP histories and file links.
//! The logical frame number advances by the valid nibbles, never by the padding.
use super::*;

const FIRST: Key = Key { frame: 0, offset: 128 };
const KEYS: usize = 256;

#[derive(Clone, Copy)]
struct Key {
    frame: u32,
    offset: u32,
}
struct Block {
    span: u32,
    next: Key,
    history: [Ima; 2],
}
impl Block {
    fn parse(raw: &[u8], key: Key, inputs: u32, total: u32, size: u64) -> Res<Self> {
        let mut r = Rd::new(raw);
        let bytes = r.u32be()?;
        let last = r.u32be()?;
        let offset = r.u32be()?;
        let end = key.offset as u64 + 32 + bytes as u64;
        let span = bytes / inputs;
        let count = nibbles(last) + 1;
        if !bytes.is_multiple_of(8 * inputs)
            || end > size
            || last / 2 >= span
            || last % 16 < 2
            || count > total - key.frame
        {
            return Err(Error::Bad("HPS block"));
        }
        if offset != u32::MAX
            && (offset < FIRST.offset || offset as u64 + 32 > size || offset > key.offset && (offset as u64) < end)
        {
            return Err(Error::Bad("HPS link"));
        }
        let mut history = [Ima::default(); 2];
        for v in history.iter_mut().take(inputs as usize) {
            r.u16be()?; // predictor and scale are repeated in the DSP frame
            v.value = r.u16be()? as i16 as i32;
            v.index = r.u16be()? as i16 as i32;
            r.u16be()?;
        }
        Ok(Self { span, next: Key { frame: key.frame + count, offset }, history })
    }
}

fn index(h: &mut Head, a: &mut Layout) -> Res<Vec<Key>> {
    let mut keys = Vec::new();
    keys.try_reserve_exact(KEYS).map_err(|_| Error::NoMemory)?;
    let mut key = FIRST;
    let mut step = 1;
    let size = h.w.len();
    let mut block = |k: Key| Block::parse(h.w.get(k.offset as u64, 32)?, k, a.inputs, a.total, size);
    for n in 0..KEYS * 256 {
        // Thin the index as it fills. At most 2 KiB of keys and 256 headers per lookup.
        if n % step == 0 {
            if keys.len() == KEYS {
                for i in 1..KEYS / 2 {
                    keys[i] = keys[2 * i];
                }
                keys.truncate(KEYS / 2);
                step *= 2;
            }
            keys.push(key);
        }
        let next = block(key)?.next;
        if next.offset == u32::MAX || next.offset <= key.offset {
            if next.frame != a.total {
                return Err(Error::Bad("HPS length"));
            }
            if next.offset != u32::MAX {
                // A backward link must name an actual block, including the last block itself.
                key = keys[keys.partition_point(|k| k.offset <= next.offset) - 1];
                while key.offset < next.offset {
                    let following = block(key)?.next;
                    if following.offset <= key.offset || following.offset > next.offset {
                        return Err(Error::Bad("HPS loop"));
                    }
                    key = following;
                }
                a.start = key.frame;
                a.end = a.total;
            }
            return Ok(keys);
        }
        key = next;
    }
    Err(Error::TooBig)
}

pub(super) fn open(h: &mut Head) -> Res<Track> {
    h.big = true;
    let mut a = Layout { code: Code::Dsp, big: true, rate: h.d(8)?, inputs: h.d(12)?, ..Default::default() };
    let last = h.d(24)?;
    a.total = nibbles(last) + 1;
    if h.id(4)? != *b"PST\0"
        || !(1..=2).contains(&a.inputs)
        || !(1000..=384000).contains(&a.rate)
        || last % 16 < 2
        || a.total > 1 << 31
        || a.inputs == 2 && h.d(80)? != last
    {
        return Err(Error::Bad("HPS head"));
    }
    a.all()?;
    for c in &mut a.channels {
        h.coef(c, 32 + c.slot as u64 * 56, true)?;
    }
    let keys = index(h, &mut a)?;
    let t = game_stream(&a)?;
    let total = a.total;
    // The game decoder's frame counter and length are local to the current block.
    a.total = 0;
    let r = Hps { game: Game::new(a), keys, total, next: FIRST };
    Ok(repeat::wrap(t, Box::new(r)))
}

struct Hps {
    game: Game,
    keys: Vec<Key>,
    total: u32,
    next: Key,
}
impl Hps {
    fn at(&self) -> u32 {
        self.next.frame - self.game.a.total + self.game.at
    }
    fn enter(&mut self, s: File, key: Key) -> Res<()> {
        let size = s.len();
        let inputs = self.game.a.inputs;
        let raw = self.game.fetch(s, 0, key.offset as u64, 32)?;
        let b = Block::parse(raw, key, inputs, self.total, size)?;
        for (c, info) in self.game.a.channels.iter_mut().enumerate() {
            info.data = key.offset as u64 + 32 + c as u64 * b.span as u64;
            self.game.hist[c] = b.history[c];
        }
        self.next = b.next;
        self.game.at = 0;
        self.game.a.total = self.next.frame - key.frame;
        Ok(())
    }
}
impl Reader for Hps {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let at = self.at();
        if at == self.total {
            return Ok(None);
        }
        let n = (self.total - at).min(1024);
        let stride = self.game.a.channels.len() * 2;
        if out.len() < n as usize * stride {
            return Err(Error::Short);
        }
        let mut done = 0;
        while done < n {
            if self.game.at == self.game.a.total {
                self.enter(s, self.next)?;
            }
            let m = (n - done).min(self.game.a.total - self.game.at);
            self.game.decode(s, Some(&mut out[done as usize * stride..]), m as usize)?;
            done += m;
        }
        packet(n as usize * stride, at as u64, n)
    }
    fn seek(&mut self, s: File, _: &Stream, to: u64) -> Res<u64> {
        if to >= self.total as u64 {
            self.next.frame = self.total;
            self.game.at = self.game.a.total;
            return Ok(self.total as u64);
        }
        let goal = to as u32;
        if goal < self.at() || goal >= self.next.frame {
            let mut key = self.keys[self.keys.partition_point(|k| k.frame <= goal) - 1];
            loop {
                self.enter(s, key)?;
                if goal < self.next.frame {
                    break;
                }
                key = self.next;
            }
        }
        // Only the requested block needs to be decoded to recover its current predictors.
        if goal - self.at() > 32_000_000 {
            return Err(Error::TooBig);
        }
        while self.at() < goal {
            let n = (goal - self.at()).min(1024);
            self.game.decode(s, None, n as usize)?;
        }
        Ok(to)
    }
}
