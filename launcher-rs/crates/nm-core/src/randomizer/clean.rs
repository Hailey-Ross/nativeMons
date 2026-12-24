//! Clean dumps' identities (randomizer::identity), by title, read from retail cartridge dumps: X, Y, Sun, Moon,
//! Ultra Sun and Ultra Moon (USA), Omega Ruby and Alpha Sapphire (USA, Rev 2). Other revisions and regions can be added.

/// (title id, card header title version, identity). Each revision needs its own line.
pub static CLEAN: &[(&str, u16, &str)] = &[
    ("0004000000055D00", 32, "types=4403a7f05a8b0cf5;abilities=c9a660b21f1dc291;evolutions=01a8eb973afb6008;trainers=8f439e6e572a3b1a;wild=7d0b4a9045529eba"),
    ("0004000000055E00", 16, "types=4403a7f05a8b0cf5;abilities=c9a660b21f1dc291;evolutions=01a8eb973afb6008;trainers=8f439e6e572a3b1a;wild=d00816e888cc8caa"),
    ("000400000011C400", 3120, "types=98f8f116e16cb108;abilities=135537dd79191b8d;evolutions=01a8eb973afb6008;trainers=a560afea13e67188;wild=c717d1ff37e65289"),
    ("000400000011C500", 3120, "types=98f8f116e16cb108;abilities=135537dd79191b8d;evolutions=01a8eb973afb6008;trainers=a560afea13e67188;wild=8483de48b5b48bcd"),
    ("0004000000164800", 32, "types=6a6c0c75c01f86c3;abilities=4f2291b44855cf00;evolutions=e4ae35fedae38ac7;trainers=b7910585db826941;wild=6450f6c42283b2a4;gifts=bf6f5df20f39b9da"),
    ("0004000000175E00", 16, "types=6a6c0c75c01f86c3;abilities=4f2291b44855cf00;evolutions=e4ae35fedae38ac7;trainers=b7910585db826941;wild=1c68023e95529444;gifts=bf6f5df20f39b9da"),
    ("00040000001B5000", 0, "types=472e69e23b5c8f68;abilities=aa1a02287d8137e6;evolutions=b8d3c80ea015ba49;trainers=0c4ed91594acec06;wild=d9a293d1d5c71279;gifts=44fad569525b309f"),
    ("00040000001B5100", 0, "types=472e69e23b5c8f68;abilities=aa1a02287d8137e6;evolutions=b8d3c80ea015ba49;trainers=0c4ed91594acec06;wild=eab711ed1f1fc24b;gifts=44fad569525b309f"),
];
