// SPDX-License-Identifier: MIT
//! Decode the referenced samples once, then mix small spans. Playback and
//! seeking allocate nothing, and seek uses the same phase and envelope as play.
use super::*;

const MAX_WAVES: usize = 512;
const MAX_SAMPLES: usize = 1536 * 1024; // i16s
const VOICES: usize = 24;
const MAX_SPANS: usize = 49152;
const CHUNK: usize = 256;
const UNIT: u32 = 1 << 22;
const PHASES: usize = 64;

pub(super) struct War {
    dir: Data,
    start: u64,
    end: u64,
}
impl War {
    pub(super) fn open(s: File, family: u8) -> Res<Self> {
        let tab = Data::read(s, family, b"WAR", if family == b'R' { b"TABL" } else { b"INFO" })?;
        let data = section(s, family, b"WAR", if family == b'R' { b"DATA" } else { b"FILE" })?;
        tab.count(0, 12)?;
        Ok(Self { dir: tab, start: data.start - if family == b'R' { 8 } else { 0 }, end: data.start + data.len })
    }
    pub(super) fn load(&self, s: File, i: u32, left: usize, mode: Mode) -> Res<Wave> {
        if i as usize >= self.dir.count(0, 12)? {
            return Err(Error::Missing);
        }
        let p = 4 + i as usize * 12;
        let off = self.dir.word(p + 4)?;
        if off == u32::MAX {
            return Err(Error::Missing);
        }
        let at = self.start + off as u64;
        let len = self.dir.word(p + 8)? as u64;
        if len < 32 || at + len > self.end {
            return Err(MALFORMED);
        }
        wave(&mut Part { src: s, at, len }, self.dir.family, left, mode)
    }
}

pub(super) struct Wave {
    pcm: Vec<i16>,
    channels: u8,
    rate: u32,
    frames: u32,
    repeat: u32,
}
pub(super) fn wave(s: File, family: u8, left: usize, mode: Mode) -> Res<Wave> {
    let info = section(s, family, b"WAV", b"INFO")?;
    let audio = section(s, family, b"WAV", b"DATA")?;
    if info.len < 16 || audio.len == 0 {
        return Err(MALFORMED);
    }
    let track = crate::stream::game(s, 0, false)?;
    decode(s, track, left, mode)
}

fn decode(s: File, (t, mut r): Track, left: usize, mode: Mode) -> Res<Wave> {
    if !(1..=2).contains(&t.channels) {
        return Err(Error::Unsupported("NintendoWare wave channels"));
    }
    let (first, n) = t.loop_points().unwrap_or((0, t.length()));
    let samples = n * t.channels as u64;
    let repeat = if t.loop_points().is_some() { (n - first) as u32 } else { 0 };
    if samples + 17 * t.channels as u64 > left as u64 {
        return Err(Error::TooBig);
    }
    if mode == Mode::Inspect {
        return description(t.channels, t.rate, n as u32, repeat);
    }
    let mut pcm = Vec::new();
    pcm.try_reserve_exact(samples as usize + 17 * t.channels as usize).map_err(|_| Error::NoMemory)?;
    let mut raw = ft_base::room::zeros(t.packet_bytes as usize)?;
    while pcm.len() < samples as usize {
        let q = r.next(s, &t, &mut raw)?.ok_or(Error::Short)?;
        let len = q.len.min((samples as usize - pcm.len()) * 2);
        if len == 0 || len % 2 != 0 {
            return Err(MALFORMED);
        }
        pcm.extend(raw[..len].chunks_exact(2).map(|v| i16::from_le_bytes([v[0], v[1]])));
    }
    from_pcm(pcm, t.channels, t.rate, repeat)
}

pub(super) fn description(channels: u8, rate: u32, frames: u32, repeat: u32) -> Res<Wave> {
    if !(1..=2).contains(&channels)
        || !(1000..=192000).contains(&rate)
        || frames == 0
        || frames > MAX_SAMPLES as u32
        || repeat > frames
    {
        return Err(MALFORMED);
    }
    Ok(Wave { pcm: Vec::new(), channels, rate, frames, repeat })
}

// A padded tail handles an interpolation window that crosses the loop end.
// The ten trailing frames hold windows around the first three frames of a
// repeated loop. Their left samples differ from those on the initial pass.
pub(super) fn from_pcm(mut pcm: Vec<i16>, channels: u8, rate: u32, repeat: u32) -> Res<Wave> {
    let c = channels as usize;
    if !(1..=2).contains(&channels)
        || pcm.is_empty()
        || !pcm.len().is_multiple_of(c)
        || pcm.len() > MAX_SAMPLES
        || !(1000..=192000).contains(&rate)
    {
        return Err(MALFORMED);
    }
    let frames = (pcm.len() / c) as u32;
    if repeat > frames {
        return Err(MALFORMED);
    }
    let old = pcm.len();
    pcm.try_reserve_exact(17 * c).map_err(|_| Error::NoMemory)?;
    pcm.resize(old + 17 * c, 0);
    pcm.copy_within(..old, 3 * c);
    pcm[..3 * c].fill(0);
    if repeat > 0 {
        let head = (frames - repeat) as i32;
        for k in 0..14 {
            let i = (if k < 4 { k } else { k - 7i32 }).rem_euclid(repeat as i32);
            let source = (3 + head + i) as usize * c;
            let target = old + (3 + k as usize) * c;
            pcm.copy_within(source..source + c, target);
        }
    }
    Ok(Wave { pcm, channels, rate, frames, repeat })
}

#[derive(Clone, Copy)]
struct Envelope {
    factor: f32,
    rise: u32,
    pause: u32,
    drop: u32,
    floor: u32,
    tail: u32,
}
const SILENT: u32 = 723 * 128;
fn fall(x: u8) -> u32 {
    match x {
        127 => 65535,
        126 => 15360,
        0..=49 => 2 * x as u32 + 1,
        _ => 7680 / (126 - x as u32),
    }
}
impl Envelope {
    fn new([a, d, s, h, r]: [u8; 5]) -> Self {
        // The rapid end of the hardware attack law is shared with the DS driver.
        const FAST: [u8; 19] = [0, 1, 5, 14, 26, 38, 51, 63, 73, 84, 92, 100, 109, 116, 123, 127, 132, 137, 143];
        let factor = if a >= 109 { FAST[(127 - a) as usize] } else { 255 - a } as f32 / 256.;
        let rise =
            if factor == 0. { 0 } else { libm::ceilf(libm::logf(1. / SILENT as f32) / libm::logf(factor)) as u32 };
        let floor = if s == 0 { SILENT } else { (-51200. * libm::log10f(s as f32 / 127.) + 0.5) as u32 };
        Self { factor, rise, pause: h as u32, drop: fall(d), floor: floor.min(SILENT), tail: fall(r) }
    }
    fn before(&self, tick: u32) -> u32 {
        if tick < self.rise {
            return (SILENT as f32 * libm::powf(self.factor, (tick + 1) as f32)) as u32;
        }
        tick.saturating_sub(self.rise + self.pause).saturating_mul(self.drop).min(self.floor)
    }
    fn decay(&self, frame: u32, off: u32) -> u32 {
        let ticks = |n: u32| (n as u64 * 192 / RATE as u64) as u32;
        if frame < off {
            return self.before(ticks(frame));
        }
        self.before(ticks(off)).saturating_add((ticks(frame - off) + 1).saturating_mul(self.tail)).min(SILENT)
    }
    fn tail(&self) -> u32 {
        (SILENT.div_ceil(self.tail) as u64 * RATE as u64).div_ceil(192) as u32
    }
}

struct Span {
    start: u32,
    stop: u32,
    age: u32,
    off: u32,
    phase: u64,
    step: u32,
    left: i32,
    right: i32,
    env: u16,
    wave: u16,
    band: u8,
    j_env: u16,
}

struct Mix {
    waves: Vec<Wave>,
    envs: Vec<Envelope>,
    spans: Vec<Span>,
    curves: Vec<jaudio::envelope::Envelope>,
    kernels: Vec<[i16; 8]>,
    levels: Vec<i32>,
    work: Vec<i32>,
    at: u32,
    end: u32,
    fade: Option<u32>,
    current: usize,
    active: [u16; VOICES],
    used: usize,
}

// Windowed sinc with a narrower pass band for samples pitched upward.
// Coefficients are normalized at each fractional phase, including phase zero.
fn filters(bands: usize) -> Res<Vec<[i16; 8]>> {
    let mut out = Vec::new();
    out.try_reserve_exact(PHASES * bands).map_err(|_| Error::NoMemory)?;
    for b in 0..bands {
        let scale = [1., 0.75, 0.5, 0.25, 0.125][b];
        for k in 0..PHASES {
            let mut taps = [0.; 8];
            let mut sum = 0.;
            for (j, t) in taps.iter_mut().enumerate() {
                let x = (j as f32 - 3. - k as f32 / PHASES as f32) * core::f32::consts::PI;
                let win = 0.5 + 0.5 * libm::cosf(x * 0.25);
                *t = if x == 0. { scale } else { libm::sinf(x * scale) / x * win };
                sum += *t;
            }
            let mut kernel = taps.map(|v| libm::roundf(v * 16384. / sum) as i16);
            let total: i32 = kernel.iter().map(|&v| v as i32).sum();
            kernel[3] += (16384 - total) as i16;
            out.push(kernel);
        }
    }
    Ok(out)
}

// Keep the middle of a wave free of per-tap bounds checks and divisions.
#[inline(always)]
fn dot<const CH: usize, const SIDE: usize, const N: usize>(s: &[i16; N], c: &[i16; 8]) -> i32 {
    let a = |k: usize| s[k * CH + SIDE] as i32 * c[k] as i32;
    (a(0) + a(1) + a(2) + a(3) + a(4) + a(5) + a(6) + a(7) + 8192) >> 14
}

// Specialize once per run of constant envelope gain. CH=0 plays
// an unmodified integral-rate sample, CH=1 or 2 uses the same sinc kernel.
#[optimize(speed)]
fn mix_run<const CH: usize>(
    out: &mut [i32],
    w: &Wave,
    mut phase: u64,
    mut advance: u64,
    gains: (i32, i32),
    coeff: &[[i16; 8]; PHASES],
) {
    let boundary = w.frames as u64 * UNIT as u64;
    let period = w.repeat as u64 * UNIT as u64;
    let loop_begin = w.frames - w.repeat;
    let mut repeated = false;
    for frame in out.chunks_exact_mut(2) {
        if phase >= boundary {
            if period == 0 {
                break;
            }
            phase -= period;
            if !repeated {
                repeated = true;
                // A large upward pitch can traverse a short loop many
                // times per sample. Reduce the increment only once.
                if advance > period {
                    advance %= period;
                }
                if phase >= boundary {
                    phase = boundary - period + (phase - boundary) % period;
                }
            }
        }
        let p = (phase >> 22) as u32;
        let (l, r) = if CH == 0 {
            let ch = w.channels as usize;
            let i = (p as usize + 3) * ch;
            (w.pcm[i] as i32, w.pcm[i + ch - 1] as i32)
        } else {
            let c = &coeff[((phase >> (22 - 6)) & 63) as usize];
            let base = if repeated && p < loop_begin + 3 { w.frames + 7 + (p - loop_begin) } else { p };
            let window = &w.pcm[base as usize * CH..];
            if CH == 1 {
                let v = dot::<1, 0, 8>(window.first_chunk::<8>().unwrap(), c);
                (v, v)
            } else {
                let s = window.first_chunk::<16>().unwrap();
                (dot::<2, 0, 16>(s, c), dot::<2, 1, 16>(s, c))
            }
        };
        phase += advance;
        frame[0] += l * gains.0 >> 14;
        frame[1] += r * gains.1 >> 14;
    }
}

fn gain(volume: f32) -> i32 {
    let x = volume.clamp(0., 1.);
    (x * x * libm::sqrtf(x) * 16384. + 0.5) as i32
}

// Library scans check the same references, sizes and budgets without
// reading the sample payload or allocating the playback filter tables.
pub(super) struct Plan {
    pub(super) stream: Stream,
    mixer: Option<Box<Mix>>,
}
impl Plan {
    pub(super) fn playback(self) -> Res<Track> {
        Ok((self.stream, self.mixer.ok_or(MALFORMED)?))
    }
}

#[inline]
pub(super) fn build(
    score: Score,
    mode: Mode,
    beside: Option<&dyn Beside>,
    mut load: impl FnMut(WaveId, usize) -> Res<Wave>,
) -> Res<Plan> {
    make_plan(score, mode, beside, &mut load)
}

// A zero off in the input means no scheduled release. Resolve it before
// applying exclusive groups, which can legitimately end a note at frame zero.
fn resolve_groups(notes: &mut [Note]) -> Res<()> {
    let (mut count, mut last, mut ordered) = (0, 0, true);
    for n in notes.iter_mut() {
        if n.off == 0 || n.region.one_shot {
            n.off = MAX_FRAMES;
        }
        if n.region.group != 0 {
            ordered &= n.at >= last;
            last = n.at;
            count += 1;
        }
    }
    if count < 2 {
        return Ok(());
    }
    // Sequencers emit events in time order. CWSD can list them track by
    // track. Only in that case sort compact indices, keeping the source order
    // at equal times without copying notes or allocating a stable sort buffer.
    let mut order = Vec::<u16>::new();
    if !ordered {
        order.try_reserve_exact(count).map_err(|_| Error::NoMemory)?;
        for (i, n) in notes.iter().enumerate() {
            if n.region.group != 0 {
                order.push(i as u16);
            }
        }
        order.sort_unstable_by_key(|&i| (notes[i as usize].at, notes[i as usize].track, i));
    }
    let mut groups = [u16::MAX; 256];
    let len = if ordered { notes.len() } else { count };
    for j in 0..len {
        let i = if ordered { j } else { order[j] as usize };
        let group = notes[i].region.group;
        if group != 0 {
            let prev = core::mem::replace(&mut groups[group as usize], i as u16);
            if prev != u16::MAX {
                let p = prev as usize;
                notes[p].off = notes[p].off.min(notes[i].at);
            }
        }
    }
    Ok(())
}

// Share the planner across bank formats. Load runs once per distinct wave during preparation.
#[inline(never)]
fn make_plan(
    mut score: Score,
    mode: Mode,
    beside: Option<&dyn Beside>,
    load: &mut dyn FnMut(WaveId, usize) -> Res<Wave>,
) -> Res<Plan> {
    let mut ids = Vec::<(WaveId, usize)>::new();
    let mut waves = Vec::new();
    let mut envs = Vec::new();
    let mut spans = Vec::new();
    let mut shapes = Vec::<([u8; 5], usize)>::new();
    let mut left = MAX_SAMPLES;
    let mut end = score.end;
    let mut bands = 1;
    resolve_groups(&mut score.notes)?;
    for (i, n) in score.notes.iter().enumerate() {
        if i % 128 == 0 {
            if beside.is_some_and(|s| s.cancelled()) {
                return Err(Error::Stopped);
            }
        }
        let id = n.region.id;
        let wave = match ids.binary_search_by_key(&id, |v| v.0) {
            Ok(k) => ids[k].1,
            Err(k) => {
                if ids.len() >= MAX_WAVES {
                    return Err(Error::TooBig);
                }
                let w = load(id, left)?;
                let size = (w.frames as usize + 17) * w.channels as usize;
                left = left.checked_sub(size).ok_or(Error::TooBig)?;
                if mode == Mode::Play && w.pcm.len() != size {
                    return Err(MALFORMED);
                }
                ids.try_reserve(1).map_err(|_| Error::NoMemory)?;
                waves.try_reserve(1).map_err(|_| Error::NoMemory)?;
                ids.insert(k, (id, waves.len()));
                waves.push(w);
                ids.len() - 1
            }
        };
        let w = &waves[wave];
        let shape = n.region.curve;
        let env = match shapes.binary_search_by_key(&shape, |v| v.0) {
            Ok(k) => shapes[k].1,
            Err(k) => {
                if envs.len() >= 1024 {
                    return Err(Error::TooBig);
                }
                shapes.try_reserve(1).map_err(|_| Error::NoMemory)?;
                envs.try_reserve(1).map_err(|_| Error::NoMemory)?;
                shapes.insert(k, (shape, envs.len()));
                envs.push(Envelope::new(shape));
                envs.len() - 1
            }
        };
        let control = &score.controls;
        let mut j = control.partition_point(|c| (c.track, c.at) <= (n.track, n.at));
        let mut cur = if j > 0 && control[j - 1].track == n.track { control[j - 1] } else { Control::default() };
        let mut start = n.at;
        let mut phase = 0u64;
        let off = n.off;
        if off <= start {
            continue;
        }
        let mut stop = if n.region.j_env != 0 {
            let curve = score.j_curves.get(n.region.j_env as usize - 1).ok_or(MALFORMED)?;
            start.saturating_add(curve.length(off - start)).min(MAX_FRAMES)
        } else if score.linear_gain {
            off
        } else {
            off.saturating_add(envs[env].tail()).min(MAX_FRAMES)
        };
        if let Some(f) = score.fade {
            stop = stop.min(f + RATE * 8);
        }
        if w.repeat != 0 && off == MAX_FRAMES {
            // A sustained wave sound with no explicit note-off gets the
            // same two passes and fade as a recorded loop.
            let step = n.ratio * cur.pitch * w.rate as f32 / RATE as f32;
            if !(0.001..=32.).contains(&step) {
                return Err(MALFORMED);
            }
            let fade = start.saturating_add(((w.frames + w.repeat) as f32 / step) as u32);
            // Replaced notes with no audible frames do not make a second voice.
            if score.notes.iter().filter(|n| n.off > n.at).nth(1).is_some() {
                return Err(Error::Unsupported("unbounded NintendoWare voice"));
            }
            score.fade = Some(fade);
            stop = fade.saturating_add(8 * RATE).min(MAX_FRAMES);
        }
        while start < stop {
            let speed = n.ratio * cur.pitch * w.rate as f32 / RATE as f32;
            if !(0.001..=32.).contains(&speed) {
                return Err(Error::TooBig);
            }
            let step = (speed * UNIT as f32 + 0.5) as u32;
            let band = if speed <= 1. {
                0
            } else if speed <= 1.34 {
                1
            } else if speed <= 2. {
                2
            } else if speed <= 4. {
                3
            } else {
                4
            };
            bands = bands.max(band + 1);
            let mut until = stop;
            if let Some(c) = control.get(j).filter(|c| c.track == n.track) {
                until = until.min(c.at);
            }
            if w.repeat == 0 {
                let remain = (w.frames as u64 * UNIT as u64).saturating_sub(phase);
                let room = remain.div_ceil(step as u64);
                until = until.min(start.saturating_add(room.min(MAX_FRAMES as u64) as u32));
            }
            if until > start {
                let pan = (n.pan + cur.pan).clamp(0, 127) as i32;
                let amplitude = n.gain * cur.gain;
                let value =
                    if score.linear_gain { (amplitude.clamp(0., 1.) * 16384. + 0.5) as i32 } else { gain(amplitude) };
                if spans.len() >= MAX_SPANS {
                    return Err(Error::TooBig);
                }
                spans.try_reserve(1).map_err(|_| Error::NoMemory)?;
                spans.push(Span {
                    start,
                    stop: until,
                    age: start - n.at,
                    off: off - n.at,
                    phase,
                    step,
                    left: value * (127 - pan).min(63) / 63,
                    right: value * pan.min(64) / 64,
                    env: env as u16,
                    wave: wave as u16,
                    band: band as u8,
                    j_env: n.region.j_env,
                });
                phase += (until - start) as u64 * step as u64;
                end = end.max(until);
            }
            let Some(c) = control.get(j).filter(|c| c.track == n.track && c.at == until) else { break };
            start = until;
            cur = *c;
            j += 1;
        }
    }
    if spans.is_empty() || end > MAX_FRAMES {
        return Err(MALFORMED);
    }
    if let Some(f) = score.fade {
        end = end.min(f.saturating_add(8 * RATE));
    }
    spans.sort_unstable_by_key(|s| s.start);
    // Costs are percentages of one 268 MHz core, including output and
    // resampling. Round up from ARM11 synthetic signal runs. Count the most
    // expensive simultaneous voices, not the total number of notes.
    let mut slots = [(0u32, 0u16); VOICES];
    let mut peak = 0u16;
    let mut first = 0;
    for (i, x) in spans.iter().enumerate() {
        while spans[first].start + CHUNK as u32 <= x.start {
            first += 1;
        }
        let direct = x.step == UNIT && x.phase.is_multiple_of(UNIT as u64);
        let cost = (if direct {
            2
        } else if waves[x.wave as usize].channels == 1 {
            3
        } else {
            4
        }) + u16::from(x.j_env != 0);
        let free = slots.iter_mut().find(|s| s.0 <= x.start).ok_or(Error::TooHeavy)?;
        *free = (x.stop, cost);
        let live = slots.iter().filter(|s| s.0 > x.start).map(|s| s.1).sum::<u16>();
        // Extra envelope restarts within any packet also cost CPU time.
        let burst = (i + 1 - first).saturating_sub(VOICES).div_ceil(16);
        peak = peak.max(8 + live + burst as u16);
    }
    let mut t = stream(Codec::Pcm, RATE, 2, 16, Some(end.into()), CHUNK as u32, 4 * CHUNK as u32)?;
    t.extra.try_reserve_exact(3).map_err(|_| Error::NoMemory)?;
    t.extra.extend_from_slice(&[b'N', b'W', peak.min(255) as u8]);
    t.pcm = Some(Format { kind: Kind::Int, bytes: 2, big_endian: false, channels: 2 });
    if mode == Mode::Inspect {
        return Ok(Plan { stream: t, mixer: None });
    }
    let mut levels = Vec::new();
    levels.try_reserve_exact(724).map_err(|_| Error::NoMemory)?;
    let mut level = 16384.0f64;
    for _ in 0..723 {
        levels.push((level + 0.5) as i32);
        level *= 0.9857119009006162; // 10^(-1/160)
    }
    levels.push(0);
    let mut work = Vec::new();
    work.try_reserve_exact(CHUNK * 2).map_err(|_| Error::NoMemory)?;
    work.resize(CHUNK * 2, 0);
    let mix = Mix {
        waves,
        envs,
        spans,
        curves: score.j_curves,
        kernels: filters(bands)?,
        levels,
        work,
        at: 0,
        end,
        fade: score.fade,
        current: 0,
        active: [0; VOICES],
        used: 0,
    };
    Ok(Plan { stream: t, mixer: Some(Box::new(mix)) })
}

impl Mix {
    #[optimize(speed)]
    fn add(&mut self, index: usize, end: u32) {
        let s = &self.spans[index];
        let wave = &self.waves[s.wave as usize];
        let env = self.envs[s.env as usize];
        let j = s.j_env.checked_sub(1).map(|i| &self.curves[i as usize]);
        let start = s.start.max(self.at);
        let stop = s.stop.min(end);
        let direct = s.step == UNIT && s.phase.is_multiple_of(UNIT as u64);
        let coeff = self.kernels[s.band as usize * PHASES..].first_chunk::<PHASES>().unwrap();
        let mut pos = start;
        while pos < stop {
            let age = pos - s.start + s.age;
            let time = if age >= s.off { age - s.off } else { age };
            let (mut change, amp) = if let Some(curve) = j {
                // Align updates to the voice, including on random seeks.
                let offset = time % 80;
                (pos + 80 - offset, curve.amplitude(age - offset, s.off))
            } else {
                let next = (time as u64 * 192 / RATE as u64 + 1) * RATE as u64;
                (pos + next.div_ceil(192) as u32 - time, self.levels[(env.decay(age, s.off) >> 7) as usize])
            };
            if age < s.off {
                change = change.min(pos + s.off - age);
            }
            change = change.min(stop);
            let gains = ((s.left * amp) >> 14, (s.right * amp) >> 14);
            if gains != (0, 0) {
                let phase = s.phase + (pos - s.start) as u64 * s.step as u64;
                let dst = &mut self.work[(pos - self.at) as usize * 2..(change - self.at) as usize * 2];
                let run = if direct {
                    mix_run::<0>
                } else if wave.channels == 1 {
                    mix_run::<1>
                } else {
                    mix_run::<2>
                };
                run(dst, wave, phase, s.step as u64, gains, coeff);
            }
            pos = change;
        }
    }
    fn keep(&mut self, i: usize) -> Res<()> {
        *self.active.get_mut(self.used).ok_or(Error::TooHeavy)? = i as u16;
        self.used += 1;
        Ok(())
    }
}

impl Reader for Mix {
    #[optimize(speed)]
    fn next(&mut self, _: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.at >= self.end {
            return Ok(None);
        }
        let n = (self.end - self.at).min(CHUNK as u32);
        let end = self.at + n;
        if out.len() < n as usize * 4 {
            return Err(Error::Short);
        }
        self.work[..n as usize * 2].fill(0);
        let prev = self.used;
        self.used = 0;
        for k in 0..prev {
            let i = self.active[k] as usize;
            self.add(i, end);
            if self.spans[i].stop > end {
                self.keep(i)?;
            }
        }
        while self.current < self.spans.len() && self.spans[self.current].start < end {
            let i = self.current;
            self.current += 1;
            self.add(i, end);
            if self.spans[i].stop > end {
                self.keep(i)?;
            }
        }
        for (k, dst) in out[..n as usize * 4].chunks_exact_mut(2).enumerate() {
            let mut v = self.work[k];
            if let Some(f) = self.fade {
                let p = self.at + k as u32 / 2;
                if p >= f && f < self.end {
                    v = (v as i64 * (self.end - p) as i64 / (self.end - f) as i64) as i32;
                }
            }
            dst.copy_from_slice(&(v.clamp(-32768, 32767) as i16).to_le_bytes());
        }
        let at = self.at;
        self.at = end;
        packet(n as usize * 4, at as u64, n)
    }
    fn seek(&mut self, _: File, _: &Stream, to: u64) -> Res<u64> {
        self.at = to.min(self.end as u64) as u32;
        self.current = self.spans.partition_point(|s| s.start < self.at);
        self.used = 0;
        for i in 0..self.current {
            if self.spans[i].stop > self.at {
                self.keep(i)?;
            }
        }
        Ok(self.at as u64)
    }
}

// Some Revolution groups put RBNK's WAVE descriptors in the header file
// and all sample bytes in a second part of the group, without an RWAR.
pub(super) fn group_sample(s: File, d: &Data, index: u32, left: usize, mode: Mode) -> Res<Wave> {
    let p = d.item(0, index as usize)?;
    if d.byte(p + 6)? != 0 || d.byte(p + 1)? > 1 {
        return Err(MALFORMED);
    }
    let code = Code::parse(d.byte(p)?)?;
    if !matches!(code, Code::P8 | Code::P16 | Code::Dsp) {
        return Err(Error::Unsupported("RBNK wave encoding"));
    }
    let inputs = d.byte(p + 2)? as u32;
    let rate = d.byte(p + 3)? as u32 * 65536 + d.short(p + 4)? as u32;
    let position = |x| if code == Code::Dsp { nibbles(x) } else { x };
    let total = position(d.word(p + 12)?);
    let mut a = Layout { code, rate, inputs, total, big: true, ..Default::default() };
    if d.byte(p + 1)? == 1 {
        a.start = position(d.word(p + 8)?);
        if a.start >= total {
            return Err(MALFORMED);
        }
        a.end = total;
    }
    let table = d.rel(p, d.word(p + 16)?)?;
    let base = d.word(p + 20)? as u64;
    if !(1..=2).contains(&inputs) {
        return Err(MALFORMED);
    }
    a.all()?;
    for c in &mut a.channels {
        let q = d.rel(p, d.word(table + c.slot as usize * 4)?)?;
        c.data = base + d.word(q)? as u64;
        if code == Code::Dsp {
            let params = d.rel(p, d.word(q + 4)?)?;
            for (k, coef) in c.coef.iter_mut().enumerate() {
                *coef = d.short(params + k * 2)? as i16;
            }
            c.init = Ima { value: d.short(params + 36)? as i16 as i32, index: d.short(params + 38)? as i16 as i32 };
        }
    }
    let track = finish(a, s.len())?;
    decode(s, track, left, mode)
}
