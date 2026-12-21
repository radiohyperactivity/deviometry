# How Deviometry measures

This explains what each reading means, how it is made and how far you can trust it. You don't need
it to use the app, but it helps when a reading surprises you.

- [In short](#in-short)
- [From antenna to reading](#from-antenna-to-reading)
- [The readings](#the-readings)
- [Total, voice and CTCSS](#total-voice-and-ctcss)
- [True peak or 99.9% peak?](#true-peak-or-999-peak)
- [The audio filter](#the-audio-filter)
- [Noise and SNR](#noise-and-snr)
- [Gain and overload](#gain-and-overload)
- [When a reading is marked as doubtful](#when-a-reading-is-marked-as-doubtful)
- [Accuracy](#accuracy)
- [Checking it yourself](#checking-it-yourself)
- [Limits](#limits)

## In short

An FM transmitter sends information by moving its frequency up and down. **Deviation** is how far
the frequency moves from its average, the carrier. The app tracks the frequency directly, so it
needs no calibration for signal strength or volume.

- **Peak +** and **Peak −** are the largest movements up and down in the last second. Compare these
  with the limit for your channel, often 5 kHz for wide and 2.5 kHz for narrow channels. The app
  does not judge whether a value is acceptable. That depends on your rules and equipment.
- Aim for an **SNR** of 40 dB or more. Noise always makes peaks read high.
- Ignore readings while the status says **Check signal**.

## From antenna to reading

1. **Receive.** The dongle samples 2.4 MHz of spectrum. It is tuned 250 kHz below your signal, to
   keep the false signal that such receivers produce at their centre (the DC spike) away from it.
2. **Find the carrier.** The app estimates the actual frequency and centres on it in software. Your
   transmitter and the dongle are never exactly on the same frequency.
3. **Channel filter, 50 kHz wide.** It lets through everything within 22 kHz of the carrier and
   blocks what is more than 28 kHz away. This is much wider than a radio channel on purpose. A
   filter that only just fits a correct signal would distort one that deviates too much, and give a
   wrong reading exactly when it matters.
4. **Measure the frequency.** 200,000 times a second, the app calculates how fast the signal's phase
   turns. That speed is the frequency at that moment:

   ```
   frequency = phase change between two samples × sample rate / 2π
   ```

5. **Audio filter.** It removes noise above the voice range. See [The audio filter](#the-audio-filter).
6. **Remove the carrier offset.** The average frequency over the window is subtracted. What remains
   is the deviation.
7. **Calculate.** All readings are calculated from the same one-second window. A new set appears
   every second.

## The readings

| Reading | Meaning |
|---|---|
| **Peak +**, **Peak −** | Largest deviation above and below the carrier in the window. They can differ, because speech is not symmetrical and neither are all transmitters. |
| **Hold +**, **Hold −** | Highest Peak + and Peak − since the last reset. Doubtful readings are never held. |
| **Average peak** | The window is divided into 50 ms pieces. This is the average of the largest deviation in each piece. It is steadier than the peaks during speech. |
| **RMS** | The effective (root mean square) deviation. For a steady tone, it is the peak divided by 1.414. |
| **99.9% peak +**, **−** | The deviation exceeded only 0.1% of the time, in each direction. See [True peak or 99.9% peak?](#true-peak-or-999-peak) |
| **Voice peak +**, **−** | The peaks after removing the CTCSS tone. Without CTCSS, they equal Peak + and Peak −. |
| **CTCSS tone** | Measured frequency of the sub-audible tone, or "none". |
| **CTCSS deviation** | Peak deviation of that tone alone. |
| **Carrier offset** | The carrier's average frequency minus the frequency you entered. It includes the dongle's own error: 1 ppm is 146 Hz at 145.9 MHz. |
| **SNR** | Signal-to-noise ratio in the 50 kHz channel. |
| **Noise (RMS)** | Estimated deviation caused by noise alone. |
| **ADC level** | Highest level at the dongle's converter, where 0 dBFS is full scale. It includes every signal in the 2.4 MHz received, not only yours. |

**The trace** shows the deviation itself, with lines at 2.5 kHz, 5 kHz and higher values as needed.
The dashed lines are the held peaks. At 10 ms and 100 ms, it is lined up so that steady tones stand
still.

## Total, voice and CTCSS

A transmitter with CTCSS sends a low tone together with the voice, and their deviations add up.
Take a voice that peaks at 3.0 kHz and a tone with 0.5 kHz deviation. The total reaches almost
3.5 kHz whenever a voice peak and a tone peak coincide.

- **Use the total (Peak + and Peak −) to check a channel limit.** The limit applies to everything
  the transmitter sends, because all of it takes up spectrum.
- **Use the voice peaks to adjust the microphone gain or voice limiter,** and the CTCSS deviation to
  adjust the tone level.

The total is often slightly less than voice plus CTCSS, because the highest peaks of the two rarely
coincide exactly.

**How the tone is found:** the app looks for a single steady tone between 60 and 260 Hz. It reports
one if the deviation is at least 50 Hz and the tone holds at least 60% of the power in that range.
It then calculates the tone's exact frequency, strength and phase, and subtracts it to get the voice
peaks. The frequency is measured, not rounded to the nearest standard tone, so you can see whether
the encoder is accurate.

The tone has to be there for the whole window. If it starts or stops during that second, its
deviation reads too low. DCS (digital squelch) is not recognised and counts as part of the voice.

## True peak or 99.9% peak?

**Peak +** and **Peak −** are true peaks: the single highest value in the window. Nothing is missed,
but one burst of noise is enough to raise them.

The **99.9% peaks** ignore the highest 0.1% of the time in each direction, which is 1 ms per second.
This makes them less sensitive to noise and clicks:

- **On a steady tone** without noise, both give the same value. With noise, the 99.9% peak is closer
  to the truth.
- **On speech, the 99.9% peak reads low.** The highest voice peaks are real but very short, so some
  of them are ignored. In our test with artificial speech, a true peak of 4.50 kHz gave a 99.9% peak
  of 4.37 kHz.

So use the true peaks to check a limit. If they are much higher than the 99.9% peaks, look at the
trace and the SNR to see whether the cause is speech or noise.

## The audio filter

Noise in FM is not evenly spread. Its strength rises with audio frequency, so most of it lies above
the voice range, where the radio sends nothing useful. Without a filter, that noise would dominate
the peaks.

The app therefore keeps everything up to **5 kHz** unchanged and removes everything above **7 kHz**.
This has consequences for the readings:

- **Normal voice and tones are not affected.** Two-way radio audio stays below about 3 kHz.
- **Anything above 5 kHz reads too low or disappears.** If a transmitter lets such audio through,
  for example because its own filter is faulty, the app won't show the resulting deviation.
- **Another instrument may give a different value** on the same signal if its filter is different. A
  wider filter gives higher readings, mostly from noise. When comparing, set the other instrument's
  low-pass filter as close to 5 kHz as you can.

**There is no de-emphasis.** FM radios boost high tones when transmitting (pre-emphasis) and receivers
reduce them again (de-emphasis). Deviation is what is actually transmitted, so it must be measured
before de-emphasis. If the other instrument has a de-emphasis setting, switch it off.

## Noise and SNR

Noise adds its own random movement to the frequency. Peaks pick out the highest value, so noise
always pushes them up, never down. These are test results for a 1 kHz tone with exactly 5,000 Hz
deviation:

| SNR | Peak + | Error | 99.9% peak + |
|---|---|---|---|
| 50 dB | 5,012 Hz | +0.2% | 5,004 Hz |
| 40 dB | 5,038 Hz | +0.8% | 5,016 Hz |
| 35 dB | 5,070 Hz | +1.4% | 5,031 Hz |
| 30 dB | 5,126 Hz | +2.5% | 5,060 Hz |
| 25 dB | 5,226 Hz | +4.5% | 5,115 Hz |
| 20 dB | 5,407 Hz | +8.1% | 5,220 Hz |

The added amount depends on the noise, not on the deviation, so it matters more for small
deviations. An unmodulated carrier never reads exactly zero for the same reason.

**How SNR is measured:** an FM signal has constant strength. Any variation in strength must
therefore come from noise, interference or a signal that came or went. The app calculates the SNR
from that variation and shows at most 60 dB.

**Noise (RMS)** is calculated from the SNR. It assumes ordinary, evenly spread noise. Compare it with
**RMS**: if they are about equal, you are measuring only noise.

## Gain and overload

The gain is always set automatically, and shown in the measuring view. It watches the ADC level:

- Above −2 dBFS, it lowers the gain at once.
- Below −14 dBFS for half a second, it raises the gain, aiming for −8 dBFS.
- In between, it changes nothing.

Gain has no direct effect on deviation, only on noise and overload. The measurement starts again
after each change, so the next reading takes a little over a second.

**Clipping** means that the signal is too strong for the converter. The deviation may still look
reasonable, but don't rely on it: in one of our tests, clipping made 5.60 kHz read as 5.94 kHz.

**The dongle can also overload before the converter,** in its tuner. The ADC level does not show
that. To check, add 10 dB of attenuation. The deviation should stay the same; if it changes, there
was overload.

**Low SNR with a good ADC level** usually means that another signal fills the converter, or that
there is interference on your channel. Bring your signal closer, or move away from the source of
interference.

## When a reading is marked as doubtful

The status then says **Check signal**. The value concerned turns amber; point at it for an
explanation. The peaks are dimmed or amber too, and are not held.

| Marked | Reason | Limit |
|---|---|---|
| SNR | Noise is raising the peaks, or the signal came or went | Below 30 dB |
| ADC level | Clipping | More than 0.01% of samples at full scale |
| Peak + and Peak − | The signal is too wide for the channel filter | Carrier movement plus deviation plus 5 kHz exceeds 22 kHz |
| "Samples lost" below the status | The computer did not keep up | Any loss the app detects |

Below 10 dB SNR, the status says **No signal** and no values are shown.

The first reading after you press the transmit button is often doubtful, because the window started
before the signal did. Wait for the next one.

## Accuracy

These are results from the automatic tests, which use computer-generated signals with exactly known
deviation:

| Test | Error |
|---|---|
| Tones of 300 to 3,000 Hz at 0.5 to 10 kHz deviation, no noise | Less than 0.1% |
| 8-bit samples, as from the dongle, at normal levels | Less than 0.2% |
| CTCSS with voice: tone deviation and voice peaks | Less than 1 Hz |
| Carrier offset up to 12 kHz | No effect on deviation |

In practice, noise and overload matter far more than these errors. With 40 dB SNR and no overload,
expect to be within about 1%. That estimate comes from the tests above; the app has not been compared
with a calibrated instrument.

**The dongle's frequency error hardly matters for deviation.** Even an error of 50 ppm changes a
5 kHz reading by only 0.25 Hz. It does affect the carrier offset directly.

## Checking it yourself

There is a classic method that needs no calibrated deviation meter: the **Bessel null**. When an FM
transmitter is modulated with a steady tone, the carrier itself disappears at certain deviations.
The first time is when:

```
deviation = 2.405 × tone frequency
```

| Tone | Deviation where the carrier disappears |
|---|---|
| 1,040 Hz | 2.50 kHz |
| 2,079 Hz | 5.00 kHz |

You need an audio generator connected to the transmitter, and a spectrum display that can separate
the carrier from the tone's sidebands. This app has no such display, so use other SDR software with a
second receiver.

1. Transmit into a dummy load, without CTCSS, and find the carrier on the spectrum display.
2. Play the tone and slowly raise its level from zero.
3. Stop the **first** time the carrier disappears. The sidebands stay.
4. The app should now show the deviation from the table.

The tone must be clean and its frequency accurate: an error of 1% there gives an error of 1% in the
result.

## Limits

- **Only FM voice signals.** Digital modes such as DMR are not supported, although the trace will
  show their frequency movement.
- **Not for broadcast FM.** Its 75 kHz deviation is far wider than the channel filter.
- **Up to about 17 kHz deviation.** Above that, the signal is marked as too wide.
- **No power measurement.** The ADC level is relative and not calibrated.
- **It is not a certified instrument.** Don't use it where regulations require calibrated equipment.
