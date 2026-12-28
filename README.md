# skylight-idl

The language that the [definitions of the SkyLight protocol](https://github.com/SugarplumProject/skylight-protocol) are going to be written in, and the tool that reads, formats and converts them. It is part of [Sugarplum](https://github.com/SugarplumProject/sugarplum), which runs the macOS UI on Linux.

The tool knows the language and none of the content: the definitions are in a repository of their own. Nothing uses the tool yet. The plan is in [SugarplumProject/sugarplum#213](https://github.com/SugarplumProject/sugarplum/issues/213).

The language is described in [`docs/SYNTAX.md`](docs/SYNTAX.md), and [`docs/examples`](docs/examples) has whole definitions.

## Use

```bash
skylight-idl check definitions            # tell what is wrong
skylight-idl fmt definitions              # write each file in its one form
skylight-idl fmt --check definitions      # only tell which files have another form
skylight-idl json definitions             # write what the files say as JSON
```

A path is a file, or a folder that is searched for `.sky` files. `-` is standard input. The top folder of the definitions needs a file `syntax.sky` with the version of the language in it. Errors go to standard error, and the exit status is 1 if there are any. Of each file, the first 20 errors are shown, and how many more there are. `NO_COLOR` turns the colors off.

The crate is also a library: `parser` reads a file into the types of `ast`, `checks` finds what is wrong with it, and `formatter` writes it again. `json` is only for the time until the tools that read JSON are gone ([SugarplumProject/sugarplum#225](https://github.com/SugarplumProject/sugarplum/issues/225)).

## Checks

`just check` runs all of them. The dev shell (`nix develop`, or direnv) has what it needs. Run `just install-git-hooks` once per clone.

## Issues

Issues are kept in one place, the [Sugarplum repository](https://github.com/SugarplumProject/sugarplum/issues). In a commit message, name an issue in full: `SugarplumProject/sugarplum#213`.

## License

[Mozilla Public License 2.0](LICENSE).

_Not affiliated with, authorized, sponsored or endorsed by Apple Inc. macOS and SkyLight are Apple's._
