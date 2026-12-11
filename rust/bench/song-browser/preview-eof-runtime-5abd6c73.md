# Linux runtime preview EOF advance

This supplements the source and decision probes with one live Rust desktop
capture. It records a real song-browser selection change and PulseAudio monitor
output; it does not infer an exact internal EOF callback time.

## Run

- Rust source revision: `5abd6c73555a4496079dfb2e682d650edba4c76a`.
- Host release executable SHA-256:
  `bc274af93544c423d4a3d9e6e5888cd38b7a116b20138f3be6ce47ea0409a4e6`.
- Fixture: existing `Switch 00` WAV (8 s, 220 Hz; SHA-256
  `763bba55c2168a721270fe2059a06863bcaf9f184b1877c1100fcafa2933d9ef`) and
  `Switch 01` WAV (120 s, 230 Hz; SHA-256
  `9fb321fb0ac1e0bf2fe46acfac4165ebf346f1146c2480165b63352ad681fae9`).
- Window: 1280x720 Xvfb on `:104`; audio: PulseAudio null sink monitor,
  s16le stereo at 44.1 kHz. The host Rust process used
  `ALSA_PLUGIN_DIR=/tmp/performous-reference-root/usr/lib/x86_64-linux-gnu/alsa-lib`
  and `PULSE_SERVER=tcp:172.17.0.2:4717`.
- Initial browser selection was Switch 01. A focused Left key was held for
  100 ms and released at monotonic time `154907268599043 ns`, selecting Switch
  00. No further input was sent during the observation.

Each monitor sample is about 169–188 ms. The two tone amplitudes below are
single-frequency DFT estimates over that sample; they are used to identify the
fixture audio, not as calibrated loudness measurements.

| Time after key release | Screenshot title | 220 Hz amplitude | 230 Hz amplitude | Evidence SHA-256 |
| ---: | --- | ---: | ---: | --- |
| +7.500 s PCM / +7.969 s image | Switch 00 | 139.27 | 21.82 | PCM `75f3b57810d39cd2f04c66a22a83f39623eeeee416c55334bd907ca06f01571f`; PNG `6ee50d941a4b4566039e7fd2559d61f6ee9338376fe2a2f05af20aba898e439c` |
| +8.500 s PCM / +8.965 s image | Switch 01 | 4.58 | 27.37 | PCM `e8dd54dec9dcbb27f01d04617b953b7adc75a2e418f1429b180a098bd7cdca8f`; PNG `79eeee029edad6e00f49b2f53f1133af1916c73c0b76ee2bda9b20e546e0e27b` |
| +9.500 s PCM / +9.957 s image | Switch 01 | 9.48 | 139.11 | PCM `637b6b95f384e0082ecb1325ae7b434cedcc4b83fc440eae376227374ea494f9`; PNG `a4e4503d45e088caf1dc040ac5493a12a266103b5af1651b9f199c19617f90df` |
| +10.500 s PCM / +10.964 s image | Switch 01 | 21.97 | 139.00 | PCM `37b93e4cfc6a506861eaad88d715de8c31dbdbf20a3867ef1cacfc4885f0cb6b`; PNG `bc4ad88f6206493819197c63eecf97bc6d7529f556ded7605c2c1e2056e367ea` |
| +15.000 s PCM / +15.455 s image | Switch 01 | 21.79 | 139.87 | PCM `ab7b66ed0f72ac3ab6cf369a058fb61f0987012fc9a1542fed68f5411dcad05a`; PNG `298534975d23b31e7306fb8a80b1d70528ce75556b47df51710ae1add6ed1fe6` |

The 220 Hz preview is present at +7.500 s and absent at +8.500 s; the new
230 Hz preview is strong by +9.500 s. The observed title change is bounded by
the +7.969 s and +8.965 s screenshot captures. This demonstrates advancement
after finite preview EOF before the regular-mode 35 s timeout. The samples do
not establish an exact EOF or title-transition timestamp.

The complete timed run record, PCM windows, and PNGs are retained outside the
repository at `/tmp/preview-eof-advance-20261211/second-evidence/`. The record
is `results.json`; it includes monotonic sample and screenshot times and SHA-256
hashes. The earlier `633b2d16` live run remains recorded in
`testing/desktop-parity/songs/preview-eof-source-probe.md` and its referenced
`/tmp/performous-cpp-native-out/captures/rust-preview-e553/live-results.json`:
Switch 00 was still selected at +10.5126 s and Switch 01 appeared by about
+37.58 s, consistent with the normal timeout. That older capture did not prove
EOF causality. Neither run says anything about physical Windows audio timing.
