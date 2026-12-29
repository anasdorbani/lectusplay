# lectusplay_core

What every LectusPlay app shares, in Rust: the names TV services use, their lists, one catalog of everything, its search, and the connection to the service. It does the same as the Java of the TV app (`app/`), and `apps/core_golden` is the proof. MIT, no `unsafe`.

**Everything again, with one command:** `apps/core/check.sh`. It asks the TV app's own classes, compares, runs the client against `tests/fake_tv.py`, then clippy, rustfmt, the benchmark and the Android build. It needs `app/build` from a Gradle build, the build image and port 18099 (or another with `PORT=`). `apps/core/cargo.sh test --release` alone uses the answers kept in `core_golden/data`.

## API
- `Client::new(service, Login::from_typed(addresses, user, password), user_agent)`: `sign_in`, `load(kind)`, `guide`, `channel_guide`, `episodes`, `movie`, `play_url`, `episode_url`, `catch_up_url`, `check_addresses`, `address`, `use_address`, `restore`. Without a login: `load_playlist`, `load_guide`, `playlist_catch_up_url`.
- Long calls take a `Cancel` and report `Progress` (`Count`, `Retry`, `Moved`). Errors are a `Problem` (`kind`, `words`, `brief`) and never hold the login; the addresses of streams do, so do not log those.
- `List` holds what a service sent. `List::save` and `List::load`, `save_guide` and `load_guide_file` keep it for the next start; a damaged file is an error.
- `Catalog::new(lists, &CatalogOptions)`: `list_titles(&Filter)`, `search`, `prepare_search`, `versions`, `categories`, `channel_groups`, `app_shelves`, `apps_of`, `get`, `find_key`, `head`, `count`. Make a new one when a list or an option changes. `Title::number` is only good within one catalog; keep `Title::key`.
- Readers for data from anywhere: `read_lists`, `read_playlist`, `read_guide`, `read_episodes`. Names: `read_name`, `read_episode`, `category_name`, `genres`, `streaming_app` and others.

## The same as the TV app?
Compared with the real Java under Robolectric:

| | answers | the same |
|---|---|---|
| Names: 19,868, with 15 answers each | 298,020 | 297,913 (99.964 %) |
| Whole services: 7, one with 55,000 titles | 22,456 | 22,456 (100 %) |

The 107 others are left out on purpose: 91 answers for names with a Greek sigma, which the Java of a computer makes small in another way before a "_" or "-", and 16 for names with a letter beyond the first 65,536 characters, which it takes for two halves. The test counts them and fails on any other. The answers come from Java on a computer; Android's own patterns treat letters outside ASCII a little differently, and that was not compared.

Not ported: the database, the front page's rows and suggestions, going over to the fastest address, posters and ratings from elsewhere.

Different on purpose: only TLS 1.2 and newer, and certificates from Mozilla's list rather than the device's; guides only in UTF-8 and Latin-1; no host names with letters outside ASCII.

## Speed
`examples/bench.rs`, made-up titles, 6 threads of a laptop processor (Core Ultra 7 255H) that was busy with other work. A phone will be slower; not measured yet.

| | 200,000 titles | 60,000 titles |
|---|---|---|
| read the service's lists (JSON) | 1.9 s | 0.55 s |
| load what was saved | 61 ms | 17 ms |
| one catalog, versions joined | 113 ms | 28 ms |
| prepare the search | 19 ms | 7 ms |
| memory of the whole program, at most | 88 MB | 32 MB |

Search per key press with 200,000 titles: half under 0.4 ms, the slowest text 1.3 ms (the middle one of nine tries each). A single try took up to 43 ms once while other programs had the processor.
