//! Built-in shell commands
//!
//! This module provides basic platform-independent commands for the shell.
//! Platform-specific commands (meminfo, reboot) should be implemented
//! by board-specific code.

use crate::shell::shell::{Command, CommandHandler, ShellIO};

fn write_u64(io: &mut dyn ShellIO, mut value: u64) {
    if value == 0 {
        io.write_byte(b'0');
        return;
    }

    let mut digits = [0u8; 20];
    let mut len = 0;
    while value != 0 {
        digits[len] = b'0' + (value % 10) as u8;
        value /= 10;
        len += 1;
    }

    while len != 0 {
        len -= 1;
        io.write_byte(digits[len]);
    }
}

// ---------------------------------------------------------------------------
// help - Display available commands or help for a specific command
// ---------------------------------------------------------------------------

/// Built-in help command implementation.
pub struct HelpCommand;

impl CommandHandler for HelpCommand {
    fn execute(&self, args: &[&str], io: &mut dyn ShellIO) -> Result<(), &'static str> {
        if args.is_empty() {
            // List all commands
            io.write_str("Available commands:\r\n");
            io.write_str("\r\n");

            for cmd in COMMANDS.iter() {
                io.write_str("  ");
                io.write_str(cmd.name);

                // Padding for alignment
                let padding = if cmd.name.len() < 12 {
                    12 - cmd.name.len()
                } else {
                    1
                };
                for _ in 0..padding {
                    io.write_byte(b' ');
                }

                io.write_str(cmd.handler.help());
                io.write_str("\r\n");
            }

            io.write_str("\r\n");
            io.write_str("Type 'help <command>' for more information on a specific command.\r\n");
        } else {
            // Show help for specific command
            let cmd_name = args[0];
            let found = COMMANDS.iter().find(|cmd| cmd.name == cmd_name);

            if let Some(cmd) = found {
                io.write_str(cmd.name);
                io.write_str(": ");
                io.write_str(cmd.handler.help());
                io.write_str("\r\n");
            } else {
                io.write_str("Unknown command: ");
                io.write_str(cmd_name);
                io.write_str("\r\n");
            }
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        "Display available commands or help for a specific command"
    }
}

/// Built-in `help` command handler.
pub static HELP_CMD: HelpCommand = HelpCommand;

// ---------------------------------------------------------------------------
// echo - Echo arguments to output
// ---------------------------------------------------------------------------

/// Built-in echo command implementation.
pub struct EchoCommand;

impl CommandHandler for EchoCommand {
    fn execute(&self, args: &[&str], io: &mut dyn ShellIO) -> Result<(), &'static str> {
        for (i, arg) in args.iter().enumerate() {
            if i > 0 {
                io.write_byte(b' ');
            }
            io.write_str(arg);
        }
        io.write_str("\r\n");
        Ok(())
    }

    fn help(&self) -> &'static str {
        "Echo arguments to output"
    }
}

/// Built-in `echo` command handler.
pub static ECHO_CMD: EchoCommand = EchoCommand;

// ---------------------------------------------------------------------------
// clear - Clear the screen
// ---------------------------------------------------------------------------

/// Built-in clear command implementation.
pub struct ClearCommand;

impl CommandHandler for ClearCommand {
    fn execute(&self, _args: &[&str], io: &mut dyn ShellIO) -> Result<(), &'static str> {
        // VT100 escape sequences:
        // ESC[2J - Clear entire screen
        // ESC[H - Move cursor to home position (1,1)
        io.write_str("\x1b[2J\x1b[H");
        Ok(())
    }

    fn help(&self) -> &'static str {
        "Clear the screen"
    }
}

/// Built-in `clear` command handler.
pub static CLEAR_CMD: ClearCommand = ClearCommand;

// ---------------------------------------------------------------------------
// version - Display kernel version
// ---------------------------------------------------------------------------

/// Built-in version command implementation.
pub struct VersionCommand;

impl CommandHandler for VersionCommand {
    fn execute(&self, _args: &[&str], io: &mut dyn ShellIO) -> Result<(), &'static str> {
        io.write_str("RISC-V Bare-Metal Kernel v");
        io.write_str(env!("CARGO_PKG_VERSION"));
        io.write_str("\r\n");
        io.write_str("Platform: ");
        io.write_str(crate::identity::platform_name().unwrap_or("unknown"));
        io.write_str("\r\n");
        io.write_str("Arch: ");
        io.write_str(crate::identity::platform_arch().unwrap_or("unknown"));
        io.write_str("\r\n");
        Ok(())
    }

    fn help(&self) -> &'static str {
        "Display kernel version information"
    }
}

/// Built-in `version` command handler.
pub static VERSION_CMD: VersionCommand = VersionCommand;

// ---------------------------------------------------------------------------
// uptime - Display system uptime (placeholder)
// ---------------------------------------------------------------------------

/// Built-in uptime command implementation.
pub struct UptimeCommand;

impl CommandHandler for UptimeCommand {
    fn execute(&self, _args: &[&str], io: &mut dyn ShellIO) -> Result<(), &'static str> {
        if let Some(seconds) = crate::time::uptime_seconds() {
            io.write_str("Uptime: ");
            write_u64(io, seconds);
            io.write_str(" seconds\r\n");
        } else {
            io.write_str("Uptime: (timer not implemented yet)\r\n");
        }
        Ok(())
    }

    fn help(&self) -> &'static str {
        "Display system uptime"
    }
}

/// Built-in `uptime` command handler.
pub static UPTIME_CMD: UptimeCommand = UptimeCommand;

// ---------------------------------------------------------------------------
// panic - Trigger a kernel panic (for testing)
// ---------------------------------------------------------------------------

/// Built-in panic command implementation.
pub struct PanicCommand;

impl CommandHandler for PanicCommand {
    fn execute(&self, _args: &[&str], _io: &mut dyn ShellIO) -> Result<(), &'static str> {
        panic!("User-requested panic from shell");
    }

    fn help(&self) -> &'static str {
        "Trigger a kernel panic (for testing)"
    }
}

/// Built-in `panic` command handler.
pub static PANIC_CMD: PanicCommand = PanicCommand;

// ---------------------------------------------------------------------------
// trap - Trigger an illegal-instruction exception (for testing)
// ---------------------------------------------------------------------------

/// Built-in trap command implementation.
///
/// Executes a deliberately illegal instruction so the fatal trap path can be
/// exercised without a debugger. This is how a board's `register_fatal_handler`
/// output gets verified, both here and during bring-up on real hardware.
pub struct TrapCommand;

impl CommandHandler for TrapCommand {
    fn execute(&self, _args: &[&str], _io: &mut dyn ShellIO) -> Result<(), &'static str> {
        // The all-zero encoding is architecturally reserved as an illegal
        // instruction on every RISC-V variant, so this traps on RV32/RV64 and
        // RV32E alike.
        #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
        unsafe {
            core::arch::asm!(".word 0x00000000");
        }

        Err("trap command requires a RISC-V target")
    }

    fn help(&self) -> &'static str {
        "Trigger an illegal-instruction trap (for testing)"
    }
}

/// Built-in `trap` command handler.
pub static TRAP_CMD: TrapCommand = TrapCommand;

// ---------------------------------------------------------------------------
// Command Registry
// ---------------------------------------------------------------------------

/// Basic platform-independent shell commands, sorted alphabetically by name.
///
/// This must be kept sorted for binary search to work correctly.
/// Board-specific implementations should extend this list with additional
/// platform-specific commands (e.g., meminfo, reboot).
pub static COMMANDS: &[Command] = &[
    Command {
        name: "clear",
        handler: &CLEAR_CMD,
    },
    Command {
        name: "echo",
        handler: &ECHO_CMD,
    },
    Command {
        name: "help",
        handler: &HELP_CMD,
    },
    Command {
        name: "panic",
        handler: &PANIC_CMD,
    },
    Command {
        name: "trap",
        handler: &TRAP_CMD,
    },
    Command {
        name: "uptime",
        handler: &UPTIME_CMD,
    },
    Command {
        name: "version",
        handler: &VERSION_CMD,
    },
];

// Compile-time check that commands are sorted
const _: () = {
    let mut i = 1;
    while i < COMMANDS.len() {
        let prev = COMMANDS[i - 1].name.as_bytes();
        let curr = COMMANDS[i].name.as_bytes();

        let mut j = 0;
        while j < prev.len() && j < curr.len() {
            assert!(prev[j] <= curr[j], "Commands must be sorted alphabetically");
            if prev[j] < curr[j] {
                break;
            }
            j += 1;
        }
        i += 1;
    }
};
