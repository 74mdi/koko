# Fixtures have to be able to fail

A fixture earns its keep by making the wrong answer look different from the right one. Before building one, work out what the wrong answer would look like as a number, and compare it with the right answer. If the two are the same number, or closer together than the measurement can resolve, the fixture proves nothing and the frame it produces is a photograph.

## The three cases that produced this rule

**A picture under the cap cannot show the cap.** The iOS picture frame seeded a 240x160 image and the picture came out about 222 points tall. That is under the 240-point cap, so the frame looked the same whether or not the cap was applied. It was read as a cap failure, in pixels, and had to be retracted.

**A picture at the cap cannot show the cap either.** The next attempt used a 1200x800 image, which at the real 359-point row wants 239.5 points of height. The cap and no-cap answers differ by half a point, which is less than the error of reading a screenshot. The frame measured exactly 240.0 points and still proved nothing.

**The one that works.** A 400x1200 image at the same row wants about 1029 points of height. Capped it draws 240; uncapped it draws 1029. The two outcomes are four times apart, so a single measurement settles it, and the unit test that asserts "at or under 240" fails loudly on the day the cap regresses.

## Rules that follow

- State both numbers in the fixture itself, as a comment: what the broken case produces and what the working case produces.
- Assert in code where a value is measurable. A screenshot is the illustration; the assertion is the evidence, and the assertion runs on every run after.
- Measure frames in code at the device scale, not by eye. A 1.94x capture read by eye is good to about ±5 px, which is ±2.5 points, and 1.7 points is a real difference that such a reading cannot see.
- A frame that needs a paragraph of explanation before it means anything is not evidence yet.
