mod backend;
mod cli;
mod config;
mod docs;
mod doctor;
mod generator;
mod lock;
mod runner;
mod templates;

use anyhow::Result;
use clap::Parser;

use cli::{
    cmd_add, cmd_build, cmd_clean, cmd_cmake, cmd_deps, cmd_new, cmd_remove, cmd_run, cmd_test,
    cmd_update, BuildOptions, Cli, CmakeOptions, Commands,
};
use docs::cmd_docs;
use doctor::cmd_doctor;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let verbose = cli.verbose;

    match cli.command {
        Some(Commands::New {
            name,
            cuda,
            mlir,
            force,
        }) => {
            cmd_new(&name, cuda, mlir, force)?;
        }
        Some(Commands::Build {
            release,
            generator,
            jobs,
            target,
        }) => {
            cmd_build(
                &BuildOptions {
                    release,
                    generator,
                    jobs,
                    target,
                },
                verbose,
            )?;
        }
        Some(Commands::Run {
            release,
            generator,
            jobs,
            args,
        }) => {
            cmd_run(release, verbose, generator, jobs, args)?;
        }
        Some(Commands::Test {
            release,
            generator,
            jobs,
        }) => {
            cmd_test(release, verbose, generator, jobs)?;
        }
        Some(Commands::Clean) => {
            cmd_clean()?;
        }
        Some(Commands::Add {
            url,
            path,
            tag,
            branch,
            rev,
            version,
            name,
            target,
        }) => {
            cmd_add(url, path, tag, branch, rev, version, name, target)?;
        }
        Some(Commands::Remove { name }) => {
            cmd_remove(&name)?;
        }
        Some(Commands::Update { name }) => {
            cmd_update(name.as_deref())?;
        }
        Some(Commands::Deps { check }) => {
            cmd_deps(check)?;
        }
        Some(Commands::Docs { stdout }) => {
            cmd_docs(stdout)?;
        }
        Some(Commands::Doctor) => {
            cmd_doctor()?;
        }
        Some(Commands::Cmake {
            path,
            release,
            target,
            build_dir,
            generator,
            jobs,
            args,
        }) => {
            cmd_cmake(
                CmakeOptions {
                    path,
                    release,
                    target,
                    build_dir,
                    generator,
                    jobs,
                    args,
                },
                verbose,
            )?;
        }
        None => {
            use clap::CommandFactory;
            let mut cmd = Cli::command();
            cmd.print_help()?;
            println!();
        }
    }

    Ok(())
}
