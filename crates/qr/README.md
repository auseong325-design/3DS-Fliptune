# ft-qr

MIT, no_std + alloc. QR Code Model 2 symbols, levels L M Q H. No camera, file system, network, font or drawing code here.

* Give `Reader::new` an owned, tightly packed 8-bit luminance image, 21–1024 points per side. Call `step` on the worker until it yields a result or an error. To cancel, drop it. It clears the image, sampled grid and decoded bytes. Each result owns its text and clears it on drop.
* For a sampled square, `decode` takes the side without margins and one byte per module in row order. Bit 0 means dark, bit 1 uncertain. A byte with any uncertain module is an erasure candidate. Correction checks every syndrome, tries ordinary errors first and retries with those locations if necessary. Per block, twice the unknown errors plus known erasures can be at most the number of check bytes.
* Thresholds come from adjacent tiles. Runs are checked across both axes and assembled into right triangles. Two timing lines, both version words when present and a search for the far alignment target constrain a projective map. Version one uses the finder edges. The other polarity, transposed symbol and an affine fallback require no second photograph. The detector retains up to 224 marks and tests at most eight candidate maps. It needs three finders. A partly covered data corner can be recoverable. A missing eye, severe glare and aliasing at one pixel per module can prevent detection.
* A decoded structured append carries index, count and parity. The page assembles the parts by index. A differing count or parity starts another set. This is for text split between letters. The parity is a grouping hint, never proof of origin. Control bytes in a binary segment are shown in hex. Micro QR and unsupported ECI assignments are outside this reader.
* The drawer's existing MIT writer shares the block sizes and alignment centres. `ft_drawer::qr::Maker` yields between blocks, column pairs and scoring bands. `make_full` is its synchronous convenience wrapper. The page splits longer input at a UTF-8 boundary, preferring a line end. Each screen stands alone and has four white modules around it.

## Reproduce

In a project worker shell, run `cargo test -p ft-qr`, `cargo test -p ft-drawer --test qr` and `cargo test -p ft-table --lib qr`. The native gallery is `cargo run --profile test -p ft-table --example qr`. The card fixture in the example is the synthetic QR032 frame from the independent OpenCV generator.

```sh
mkdir -p shots/qr
cargo build --release -p ft-qr --example corpus
python3 crates/qr/tests/corpus.py | "$CARGO_TARGET_DIR/release/examples/corpus"
bash crates/qr/tests/count.sh
```

Use a Python with OpenCV and NumPy. The script uses a fixed seed and binary stdout. It measures all versions and levels on square samples and both frame sizes. Each distortion uses versions 1–12 and all four levels at 400×240. The exposure does not combine distortions except for mirror with inverted luminance. The corner is a circle of radius four modules on the lower right. The ARM count covers the reader for one generated address, excluding camera service, RGB conversion, scheduling and drawing.

OpenCV's version 21 in the test environment draws its last alignment centres at 92 instead of 94. The reader checks for four intact shifted targets before using that nonstandard layout. Its extra reservations at the finders shorten the stream, so the missing end is marked as erased. The native version 21 path uses 94. Run `cargo test -p ft-qr --test footprint -- --nocapture` for the host heap high water mark including a grey frame.
