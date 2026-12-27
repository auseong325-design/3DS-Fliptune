Index files as older versions of the player have written them, for the card that `older()` in `../tests.rs` makes up:
`3.ftl` and `4.ftl` preserve formats 3 and 4. Keep their original bytes.

When `VERSION` in `../index.rs` is raised: before the change, run
`cargo test -p ft-library write_an_index -- --ignored`, put `index.ftl` here under the number of the version, and add it to
`an_index_of_an_older_version`.
