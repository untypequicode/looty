# 0025 - Missing LaTeX packages are added to the instance with tlmgr

Status: accepted

Context: the backend image ships a selection of Debian's TeX Live (about 1 GB). A document that uses a package outside it (`moderncv`, `fontawesome5`, a babel language, a TikZ library) stopped with `File 'x.sty' not found` and nothing could be done from Looty. Notebooks already solve the same problem with an explicit "Install" button (ADR 0008), so the owner wanted the same for LaTeX: any LaTeX document should compile.

Decision:

**Instance-wide, not per project.** A TeX package is a system resource, unlike a notebook's `requirements.txt`. An installed package goes into one TeX tree of the instance, `uploads/latex/texmf`, which every server compilation reads (`TEXMFHOME`). It lives in the files volume, so it survives image updates and is part of backups. A `latex_packages` row records who added it, from which project and when, for the administration page.

**`tlmgr --usermode` on the image's TeX Live.** Debian's `tlmgr` works in user mode against the frozen repository of the same year (`https://ftp.math.utah.edu/pub/tex/historic/systems/texlive/<year>/tlnet-final`, the year read from `tlmgr --version`); the current repository refuses an older release. `LATEX_TLMGR_REPOSITORY` overrides it (a mirror, or the current repository in the months before a release is frozen). `tlmgr` resolves a missing file to its package (`search --global --file`), installs it with its dependencies and regenerates font maps (`updmap-user`, into `uploads/latex/texmf-var`, then used as `TEXMFVAR` by compilations). The image only gains `xz-utils`. One `tlmgr` command runs at a time.

**Explicit, one click per chain.** A failed compilation parses its log for missing files (`.sty`, `.cls`, `.ldf`, `.tfm`, TikZ libraries, `.bbx`, `.bst`) and returns each with its package. Someone who can edit the project sees "Install and compile again": it installs the first package, compiles, and goes on while another file is missing, ten packages at most. Only names of TeX Live packages are accepted, from the TeX Live repository. The administration can turn this off (`latex_install_enabled`) and remove a package. The demo refuses it like compilation.

**Unused packages are removed by hand, in one click.** The TeX engine lists the files it read (`-recorder`), BibTeX names its style file, and the package database of the tree says which package each one belongs to: `latex_packages.last_used_at` keeps the date (to the day). The administration sees it with the size of each package and can remove those unused for 90 days. `tlmgr remove` runs with `--no-depends`: by default it also removes the packages that the removed one depends on, even when they were added for another project.

**Not on PCs.** A project compiled through a PC tunnel or by the desktop app uses that computer's TeX: Looty shows the missing package and the `tlmgr install` command, and never installs anything there.

Alternatives: `texlive-full` in the image (about 5 GB more for every instance, and still no answer for packages outside Debian); an official TeX Live in the image instead of Debian's (a full image rework for the same result); Tectonic, which downloads on demand (another engine, with known gaps around biber and some packages).

Consequences: the first missing package of an instance costs a download of the repository database (a few seconds) and the package itself. When the image moves to a new TeX Live year, packages added for the old year stay in the tree and may mismatch; removing and adding them again in Administration fixes it, and `looty doctor` checks that the tree is writable and the repository reachable.
