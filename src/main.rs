mod backend;
mod cli;
mod config;
mod cuda;
mod deps;
mod docs;
mod doctor;
mod generator;
mod lock;
mod runner;
mod templates;
mod watch;
mod workspace;

use anyhow::Result;
use clap::Parser;

use cli::{
    cmd_add, cmd_build, cmd_clean, cmd_cmake, cmd_deps, cmd_eject, cmd_ide, cmd_init, cmd_new,
    cmd_remove, cmd_run, cmd_test, cmd_update, cmd_watch, BuildOptions, Cli, CmakeOptions,
    Commands,
};
use docs::cmd_docs;
use doctor::cmd_doctor;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let verbose = cli.verbose;

    match cli.command {
        Some(Commands::New {
            name,
            lib,
            cuda,
            mlir,
            template,
            ide,
            force,
        }) => {
            cmd_new(&name, lib, cuda, mlir, template, ide, force)?;
        }
        Some(Commands::Init {
            name,
            lib,
            cuda,
            mlir,
            template,
            ide,
            force,
        }) => {
            cmd_init(name, lib, cuda, mlir, template, ide, force)?;
        }
        Some(Commands::Build {
            release,
            generator,
            jobs,
            target,
            profile,
            package,
            reconfigure,
            keep_cmake,
        }) => {
            cmd_build(
                &BuildOptions {
                    release,
                    generator,
                    jobs,
                    target,
                    profile,
                    package,
                    reconfigure,
                    keep_cmake,
                },
                verbose,
            )?;
        }
        Some(Commands::Run {
            release,
            generator,
            jobs,
            profile,
            package,
            args,
        }) => {
            cmd_run(release, verbose, generator, jobs, profile, package, args)?;
        }
        Some(Commands::Test {
            release,
            generator,
            jobs,
            profile,
            package,
        }) => {
            cmd_test(release, verbose, generator, jobs, profile, package)?;
        }
        Some(Commands::Watch {
            release,
            test,
            run,
            generator,
            jobs,
            profile,
            package,
            interval,
            args,
        }) => {
            cmd_watch(
                release, test, run, generator, jobs, profile, package, interval, args, verbose,
            )?;
        }
        Some(Commands::Clean { cache, package }) => {
            cmd_clean(cache, package)?;
        }
        Some(Commands::Add {
            url,
            path,
            vcpkg,
            conan,
            tag,
            branch,
            rev,
            version,
            name,
            target,
        }) => {
            cmd_add(url, path, vcpkg, conan, tag, branch, rev, version, name, target)?;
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
        Some(Commands::Eject) => {
            cmd_eject()?;
        }
        Some(Commands::Ide { editor }) => {
            cmd_ide(&editor)?;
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
