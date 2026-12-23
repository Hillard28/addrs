# libpostal dictionary fixture

A made-up tree in the layout of libpostal's `resources/dictionaries`, and the
list of lines to leave out of it. The tests of `cargo xtask
convert-libpostal-dicts` convert it. No line is copied from libpostal's lists
as a whole; the sources and commits in `exclusions.toml` are made up too.
