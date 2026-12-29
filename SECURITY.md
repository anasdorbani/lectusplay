# Safety

**Found a way to harm somebody with LectusPlay?** Please don't write it in a public issue. Use GitHub's own form, which only the maker of LectusPlay can read: [Report a vulnerability](https://github.com/anasdorbani/lectusplay/security/advisories/new).

Say what can happen, how to see it, and in which version. Leave out real logins and addresses. You will get an answer there, and your name in the notes of the fix if you like.

Only the newest version gets fixes.

## What to expect of it

- Logins and keys are kept on the device without encryption, and in backup files. Whoever controls the device can read them.
- LectusPlay Home speaks plain HTTP and is made for your own network and Tailscale. It refuses other callers. Don't open its port to the internet.
- The limits for people keep children and guests on the right side. They are no protection against somebody who controls a device.
