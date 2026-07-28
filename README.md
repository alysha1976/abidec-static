# abidec-static

Decode statically sized ABI return data into typed values. The command takes a
comma separated type list and a hex payload, then prints one `type value` line
per decoded word.

```
cargo run --quiet -- uint256,address 0x000000000000000000000000000000000000000000000000000000000000001f0000000000000000000000001111111111111111111111111111111111111111
```

```
uint256 31
address 0x1111111111111111111111111111111111111111
```

Supported types are `uintN`, `intN`, `address`, `bool` and `bytes32`, where `N`
is a multiple of 8 up to 256; a bare `uint` or `int` means 256 bits. Payloads
must be 32-byte aligned and canonically encoded, so dirty padding and bool words
other than 0 or 1 are rejected.

Run the inline unit tests with `cargo test`.
