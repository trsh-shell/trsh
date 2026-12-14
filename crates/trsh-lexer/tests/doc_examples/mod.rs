//! The design doc's examples, shared by the snapshot tests in `docs.rs` and the property
//! tests in `props.rs`.

pub const OVERVIEW: &str = r#"#!/usr/bin/env trsh
let branch = $(git branch --show-current)
let data = from_json($(curl -s ${env.API_URL}))

for item in data.items
    if item.qty > 0
        echo "${item.name} is in stock"

git push origin $branch
"#;

pub const VALUES: &str = r#"let name = "world"
let count = 0
let files = ["a b.txt", "c.txt"]
let cfg = {host: "localhost", port: 8080}

set count = count + 1
set cfg.port = 9090
echo $name ...$files
"#;

pub const ENVIRONMENT: &str = r#"echo ${env.HOME}
let editor = env.EDITOR else "vi"
set env.RUST_LOG = "debug"
unset env.RUST_LOG
RUST_LOG=debug cargo run        # for one command only
"#;

pub const SCOPING: &str = r#"if fast
    let mode = "quick"
echo $mode                          # error: `mode` isn't declared here

let mode = if fast then "quick" else "full"   # if is an expression

let path = args[0]
let path = expand(path)             # shadowing: step-by-step transforms
"#;

pub const CMD_SCOPE: &str = r"cmd build
    cd ./frontend        # only for the duration of `build`
    npm run build

build
pwd                      # unchanged
";

pub const EXPRESSIONS: &str = r"let total = a + b
if n > 0 and n < 10
    echo in range
let n = len(lines($(git log --oneline))) + 1
let adults = [u.name for u in users if u.age >= 18]
rsync -a dist host:/srv/${stage}-blue
";

pub const CAPTURE: &str = r"let branch = $(git branch --show-current)     # an external program
let plan = $(deploy prod --dry)                # a cmd: its stdout, like any program
let fixes = $(git log --oneline | grep fix)    # a pipeline: the last stage's stdout
";

pub const PIPES: &str = r"git log --oneline | shout | head -n 5
sort <<< $names
";

pub const STRINGS: &str = r#"'no $interpolation here'
"hello $name"
"branch: $(git branch --show-current)"
"total: ${a + b}"
"user: ${user.name}"
"$file.txt"                 # $file followed by ".txt"
"#;

pub const CMD_DEPLOY: &str = r#"cmd deploy stage ...hosts --dry -v/--verbose --region=us-east-1 --retries=3
    # Deploy the app to STAGE on the given HOSTS.
    if dry
        echo "would deploy to $stage"
        return
    for h in hosts
        rsync -a ./dist $h:/srv/$stage

deploy prod web1 web2 --dry
deploy prod web1 --region eu-west-1 -v
"#;

pub const SUBCOMMANDS: &str = r#"cmd deploy -v/--verbose --stage=staging
    let host = host_for(stage)        # setup: runs before any subcommand

    cmd prod --dry
        rsync -a dist $host:/srv

    cmd rollback version
        if verbose
            echo "rolling back $stage to $version"

    default
        echo "usage: deploy [prod|rollback]"
"#;

pub const FUNCTIONS: &str = r"fn adults(users, min_age = 18)
    return [u for u in users if u.age >= min_age]

fn host_for(stage)
    return trim($(lookup-host $stage))

let names = adults(users, min_age = 21)
";

pub const SCRIPT_ARGS: &str = r"#!/usr/bin/env trsh
args stage --dry
";

pub const SHORTHANDS: &str = r#"let out = $(git describe) else "none"
fail "msg"
raise $e
exit 1
"#;

pub const ALL: &[&str] = &[
    OVERVIEW,
    VALUES,
    ENVIRONMENT,
    SCOPING,
    CMD_SCOPE,
    EXPRESSIONS,
    CAPTURE,
    PIPES,
    STRINGS,
    CMD_DEPLOY,
    SUBCOMMANDS,
    FUNCTIONS,
    SCRIPT_ARGS,
    SHORTHANDS,
];
