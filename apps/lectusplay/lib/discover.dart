import 'data.dart';

/// What is known from outside the person's own services: suggestions, marks and what people wrote.
/// The core asks (apps/core/src/discover.rs), here is only what the screens get.

/// A row of the person's own titles, such as "For you", with "Because you watched Charade" beside it.
class Suggested {
  const Suggested(this.title, this.items, {this.note = '', this.notes = const {}, this.group = ''});
  final String title, note;

  /// "Horror" when it is what is popular of that kind only; then it goes before the newest of the same kind.
  final String group;
  final List<Item> items;

  /// For some titles a few words of their own by their id, such as "season 2, episode 9" among new episodes.
  final Map<String, String> notes;
}

/// One mark as its place writes it: "Rotten Tomatoes" and "93%".
class Mark {
  const Mark(this.from, this.value, [this.ten = 0]);
  final String from, value;

  /// The same from 0 to 10, to compare; 0 for letters, or when nobody needs it.
  final double ten;
}

class Review {
  const Review(this.who, this.from, this.text, {this.day = '', this.mark = 0});
  final String who, from, text, day;

  /// Out of ten; 0 when none was given.
  final int mark;
}

/// Everything outside places know of one title.
class Told {
  const Told({this.marks = const [], this.reviews = const [], this.critics = const [], this.plot = '', this.wide = '', this.trailer = '', this.cast = const [], this.director = '', this.from = const []});
  final List<Mark> marks;
  final List<Review> reviews;

  /// What critics said, in paragraphs, told by Wikipedia.
  final List<String> critics;
  final String plot, wide, director;

  /// A page at YouTube, or ''.
  final String trailer;
  final List<String> cast;

  /// Which places are to be named for it, with their licence.
  final List<String> from;

  /// Worth a page of its own.
  bool get any => reviews.isNotEmpty || critics.isNotEmpty || marks.length > 1;
}

// ---- Home

/// A new title for the big picture. [item] has the wide picture and the story when anybody has them; [word] is "Out now", "New season" or "New episode".
class Latest {
  const Latest(this.item, this.word, {this.trailer = ''});
  final Item item;
  final String word;

  /// A page at YouTube, or ''.
  final String trailer;
}

/// A film that comes to cinemas. It is not in the lists and cannot be played.
class Coming {
  const Coming({required this.id, required this.name, required this.date, this.genre = '', this.about = '', this.wide = '', this.poster = '', this.trailer = '', this.bell = false});
  final int id;
  final String name, genre, about, wide, poster, trailer;

  /// In the person's country.
  final DateTime date;

  /// The person wants to be told when it can be watched: [Library.tellMe].
  final bool bell;
}

/// A film the person's services know, on a channel this evening.
class Tonight {
  const Tonight(this.channel, this.programme, this.film);
  final Channel channel;
  final Programme programme;
  final Item film;
}
