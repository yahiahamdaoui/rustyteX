# This fork

It is [rustyteX](https://github.com/mouradbenabdallah/rustyteX) with security fixes that always have to
stay, and only for Windows. `patches.sh` lists them. The app looks for updates here, not upstream.

Packages, downloads and builds for Linux and macOS are gone. Their lines in `src/` are still there: Windows
builds skip them, and without them most changes from upstream would be conflicts. If *Build* gets new jobs for
other systems from upstream, remove them in the merge.

Nothing from upstream gets in by itself. The workflow *Upstream* looks once a day and opens an issue if
there is something new. Then:

1. **Review** every change up to the newest commit: `git fetch https://github.com/mouradbenabdallah/rustyteX main`,
   then `git diff main...FETCH_HEAD`. Read the code, not its description. Note the commit.
2. **Merge** exactly that, after the owner agreed: `bash .github/upstream.sh COMMIT`. It stops if a patch got
   lost, or if both changed the same code. This fork keeps its own version number.
3. **Version**: `bash .github/release.sh`, then `git push origin main`. Wait until *Build* has passed.
4. **Publish**, after the owner agreed: `git tag vX.Y.Z && git push origin vX.Y.Z`. *Build* then makes the
   release, and the app offers it under *Update*.
