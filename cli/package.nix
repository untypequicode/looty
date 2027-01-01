{ lib, rustPlatform, installShellFiles, stdenv }:

rustPlatform.buildRustPackage {
  pname = "looty-cli";
  version = (lib.importTOML ./Cargo.toml).package.version;

  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./src ./tests ];
  };
  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [ installShellFiles ];

  # The desktop application also provides bin/looty: here the command is looty-cli, so that both can be installed.
  postInstall = ''
    mv $out/bin/looty $out/bin/looty-cli
  '' + lib.optionalString (stdenv.buildPlatform.canExecute stdenv.hostPlatform) ''
    for shell in bash zsh fish; do
      $out/bin/looty-cli completions $shell > looty-cli.$shell
      installShellCompletion --cmd looty-cli --$shell looty-cli.$shell
    done
  '';

  meta = {
    description = "Command line client for a Looty server: tasks, agenda and Markdown pages";
    homepage = "https://github.com/untypequicode/looty";
    license = lib.licenses.gpl3Only;
    mainProgram = "looty-cli";
  };
}
