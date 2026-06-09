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

Supported types are `uintN`, `intN`, `address`, `bool` and `bytes32`. Payloads
must be 32-byte aligned and canonically encoded; dirty padding is rejected.

Run the inline unit tests with `cargo test`.
