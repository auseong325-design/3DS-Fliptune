# SPDX-License-Identifier: MIT
"""Pack the approved 60 Hz opening up to the live model. To bring in the masters again,
run intro.py with the directory holding turn.rgb, insert.rgb and sound/B.wav.
The application builds from the compact sources in brand, without the promo renderer.
"""
from pathlib import Path
import sys
import wave
import numpy as np

BRAND = Path(__file__).resolve().parent / 'brand'


def import_take(take):
    import cv2
    from scipy import signal
    from scipy.io import wavfile

    ink = np.memmap(take / 'turn.rgb', mode='r', dtype='u1', shape=(76, 192, 256, 3))[:33, 10:114, 76:180]
    assert not ink[:, :4].any() and not ink[:, -4:].any() and not ink[:, :, :8].any() and not ink[:, :, -8:].any()
    assert (ink[:21] == ink[:21, :, :, :1]).all()
    # Frame 42 has already resolved into the model. Keep the note heads and brass glint
    # from this take until the last six frames, where the live meshes take over.
    src = np.memmap(take / 'insert.rgb', mode='r', dtype='u1', shape=(195, 1040, 1040, 3))
    change = np.stack([cv2.resize(frame[20:1020, 20:1020], (200, 200), interpolation=cv2.INTER_AREA)
                       for frame in src[33:58]])
    np.savez_compressed(BRAND / 'opening.npz', lines=ink[:21, 2:102, 2:102, 0],
                        dots=ink[21:, 4:100, 8:96], change=change)
    # Keep stereo at the native rate. Undo the 3 dB banner trim just once, equally on both sides.
    rate, pcm = wavfile.read(take / 'sound/B.wav')
    assert rate == 48000 and pcm.shape == (156000, 2) and pcm.dtype == np.int32
    pcm = signal.resample_poly(pcm / 2**31, 32728, rate, axis=0, window=('kaiser', 10)) * 10**(3 / 20)
    assert abs(pcm).max() < .9
    wavfile.write(BRAND / 'opening.wav', 32728, np.rint(pcm * 32767).astype('<i2'))


def pictures(group):
    def sheet(name, frames, size, fmt, smooth=False):
        h, w = frames.shape[1:3]
        page = np.zeros((*size, *frames.shape[3:]), dtype='u1')
        for n, frame in enumerate(frames):
            x, y = (n % 5) * w, (n // 5) * h
            page[y:y+h, x:x+w] = frame
        group.texture(name, page, fmt=fmt, smooth=smooth, dither=False)

    with np.load(BRAND / 'opening.npz', allow_pickle=False) as f:
        sheet('INK', f['lines'], (512, 512), 'l4')
        # Two rows per drawing fit twelve full-colour poses on a single 512 x 256 texture.
        sheet('DOTS', f['dots'].reshape(24, 48, 88, 3), (256, 512), 'rgb565')
        sheet('RESOLVE', f['change'], (1024, 1024), 'etc1', True)


def music(pack, rate):
    with wave.open(str(BRAND / 'opening.wav'), 'rb') as track:
        assert (track.getnchannels(), track.getsampwidth(), track.getframerate()) == (2, 2, rate)
        samples = np.frombuffer(track.readframes(track.getnframes()), '<i2').reshape(-1, 2)
    # In installed and 3DSX captures the box reaches the first bell one display tick
    # after the audio, relative to three tab clicks. Keep the entire ring-out intact.
    samples = np.pad(samples, ((round(rate / 60), 0), (0, 0)))
    for name, channel in zip(('MUSIC', 'MUSIC_RIGHT'), samples.T):
        pack.add(name, channel / 32767., rate)


if __name__ == '__main__':
    import_take(Path(sys.argv[1]))
