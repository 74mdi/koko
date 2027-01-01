# The picture band, in two frames

`big-picture-frame.png` is a simulator frame from ios.yml run 53108175115 (2027-01-01, commit on main after the settings
work). It shows the seeded 400x1200 picture drawn at the 240-point cap: one run of saturated rows, y 938..1657, 720 px
tall - 240.0 pt at 3x - with the file's name and size under it.

`band-cut-to-347.png` is the same frame with everything below y 1285 removed, which is what the check's old
"lower half only" window effectively measured when the band started above the middle of the screen. It is the negative
control: 347 px of a 720 px picture.

`scripts/check-picture-band.py` reads every run of saturated rows in the whole frame and requires one of them to be 720
px within 2 px. `scripts/check-picture-band-test.sh` runs it against both frames and asserts the pair - the good frame
accepted with its number, the cut one rejected with the reason. That test runs in `frame-check.yml`, so a change to the
scan is exercised in seconds rather than by a fifteen-minute simulator run; the check failed three times on 2027-01-01
before the frames existed to test it with.
