//! A film in several files is one, and it is known what is in each of them.

mod home;
use home::*;

#[test]
fn a_film_in_several_files() {
    let d = Dir::new();
    d.all(&["Lamps (1931)/Lamps (1931) cd1.avi", "Lamps (1931)/Lamps (1931) cd2.avi", "Lamps (1931)/Lamps (1931) cd3.avi"]);
    d.put("Lamps (1931)/Lamps (1931) cd2.srt", "1\n00:00:01,000 --> 00:00:02,000\nTwo\n");
    let l = begun(&d, "");
    settled(&l);
    let m = named(&l, Sort::Movie, "Lamps");
    let f = &m.files[0];
    assert_eq!((m.files.len(), f.parts.len(), f.rest.len()), (1, 2, 2));
    assert_eq!(f.rest.iter().map(|r| r.way.as_str()).collect::<Vec<_>>(), f.parts);
    assert!(f.inside.ms > 0 && f.rest.iter().all(|r| r.inside.ms == f.inside.ms && r.size > 0 && r.id.len() == 32));
    assert_eq!((m.ms(), f.beside.len(), f.rest[0].beside.len(), f.rest[1].beside.len()), (f.inside.ms * 3, 0, 1, 0));
    assert_eq!(f.chapters().len(), f.inside.chapters.len() * 3);
    // By the number of any part it is the same film.
    let shelf = l.shelf();
    assert_eq!(shelf.find(&f.rest[1].id).map(|i| i.id.clone()), Some(m.id.clone()));
}
