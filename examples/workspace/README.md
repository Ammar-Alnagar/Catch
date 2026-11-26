# Workspace Example

Demonstrates a **catch workspace** — a monorepo with two members sharing a root
`catch.toml`.

## Structure

```
workspace/
├── catch.toml          # Workspace root: [workspace] with members = ["app", "lib"]
├── app/
│   ├── catch.toml      # App package: depends on ../lib via path dependency
│   └── src/main.cpp
└── lib/
    ├── catch.toml      # Library package: type = "lib"
    ├── include/mylib/math.hpp
    └── src/math.cpp
```

## Build All Members

```sh
# From workspace root:
catch build            # builds all members in topological order (lib → app)
catch build -p app     # build only the app member
catch build -p mylib   # build only the library
```

## Run the App

```sh
catch run -p app
```

## What It Shows

- `[workspace]` root manifest with `members` and `default_members`
- Path dependency (`path = "../lib"`) for intra-workspace linking
- Topological build ordering (library compiled before app)
- `-p / --package` flag to target individual members
