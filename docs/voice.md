# Voice

**Decision:** the app carries its own voice, [Supertonic 3](https://huggingface.co/Supertone/supertonic-3),
a small AI model that runs on the device without a connection (`crates/voice`). If it cannot start, the
system voice reads instead. In a browser, the browser's voice does.

## Why this one

Twelve questions of the app, read by each voice and transcribed back with Whisper `small`. Times are
on a desktop processor with four threads. The sample is small: it rules voices out, it does not rank
the close ones.

| Voice | Download | Words wrong | Time per second of sound |
| --- | --- | --- | --- |
| Piper `davefx` | 21 MB | 8 % | 0.26 s |
| Piper `sharvard` | 23 MB | 8 % / 16 % (man / woman) | 0.25 s |
| Piper `miro` | 21 MB | 18 % | 0.27 s |
| Supertonic 3, 5 steps | 129 MB | 11 % / 13 % | 0.22 s |

Almost all of Supertonic's errors were digits, so `crates/voice/src/words.rs` writes numbers out in
words before reading them: with that, "1931" and "Felipe II" come back right. Whisper misheard
common words such as "quién" from Piper, which also needs espeak-ng, and that is GPL.

## Good to know

- The model does not say when each word sounds. The app estimates it from the length of the words.
- It adds about 145 MB to the app, and the app takes about 400 MB of memory on the emulator.
- Ten voices come with it; `STYLE` in `crates/voice/src/synth.rs` picks one.
- **Not checked yet on a real phone:** how long it takes to start speaking on a modest one.
- Its licence (OpenRAIL-M) allows commercial use and forbids some uses. A copy has to go with
  the app: `docs/licences/supertonic-3-openrail-m.txt`.
