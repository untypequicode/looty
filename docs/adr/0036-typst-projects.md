# 0036 - Typst projects compile on the server, in a sandboxed process of the backend itself

Status: accepted

Context: people who write reports asked for Typst next to LaTeX (#666): a lighter syntax, and a compiler fast enough to show the PDF while typing. Looty is self-hosted and must keep working without a third party at runtime.

Decision:

**The `typst` crate, in the server.** No binary to add to the image (LaTeX is about 1 GB). The crate sits in `backend/crates/typst` and knows nothing of Looty: a folder in, a PDF and a report out.

**One process per compilation.** A Typst document is a program. The server runs itself again (`backend typst-compile …`) with an empty environment, as the unprivileged user of the TeX tools in the Docker image (`LATEX_UID`), with 4 GiB of address space and 30 seconds at most, two at a time (half the cores of a larger machine, six at most). It has a lower CPU priority than the server, and Linux stops it first when the machine runs out of memory. A crash, an endless loop or a memory bomb ends that process only. The compiler reads the project copy and the package folder, nothing else, and has no network. WebAssembly plugins of packages run in Typst's own interpreter, without system access, inside these same limits: there is no other plugin mechanism.

**One compilation for everyone on the same text.** Each person with the file open asks for a compilation after a pause in typing. A project compiles one request at a time, and a request whose files and date are those of the last successful PDF gets that answer without compiling. The editor waits for a pause as long as the last compilation took (0.6 to 5 seconds), so a long document does not keep the server busy.

**Fonts: those shipped with Typst and those of the project.** The fonts of the server are not used, so a document gives the same PDF on every instance. A font is added by dropping its file in the project.

**Packages: added on request, for the instance**, as for LaTeX (ADR 0025). Typst itself would download a package during the compilation; here the compilation reports it as missing and someone who can edit the project adds it with one click. The server then downloads the exact version from Typst Universe (or `TYPST_PACKAGE_REPOSITORY`, a mirror) into `uploads/typst/packages/preview`. The administration can turn this off and remove a package. An instance without internet access compiles everything that needs no package, and its administrator can put packages by hand in the same folder (`preview/<name>/<version>`, or `local/<name>/<version>` for house templates imported as `@local/…`).

**Unused packages are removed by hand, in one click.** The compiler reports the packages it read, and `typst_packages.last_used_at` keeps the date (to the day). The administration sees it with the size of each package and can remove those unused for 90 days. Nothing is removed automatically: without access to the repository, an old project could no longer be compiled. Packages put in the folder by hand are never touched.

**Synchronised preview from the compiler's own positions.** Each compilation returns where the text of each source line starts in the PDF. The PDF follows the cursor, and a double-click in the PDF goes back to the line. The PDF viewer replaces the document in place, without going back to the first page.

Alternatives: the WebAssembly compiler in the browser (no server load, but about 30 MB to download, fonts and packages to serve to every browser, and the public link and portals would still need a PDF made on the server); the `typst` command line in the image (same isolation work, no positions).

Consequences: the backend binary grows with the compiler and its embedded fonts. Compiling on one's own PC (ADR 0020) stays for LaTeX only. A new Typst version comes with a new Looty version and may change a layout slightly.
