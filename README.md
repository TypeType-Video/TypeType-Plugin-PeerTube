<div align="center">
  <img src="https://raw.githubusercontent.com/TypeType-Video/TypeType/main/assets/banner.svg" alt="TypeType" width="100%">
  <h1>PeerTube for TypeType</h1>
  <p>The official PeerTube plugin for TypeType servers.</p>
</div>

You want to know the current position of TypeType about AI ? Go check [this](https://github.com/TypeType-Video/TypeType/blob/dev/AI_TRANSPARENCY.md).

The official PeerTube plugin for [TypeType](https://github.com/TypeType-Video). It adds PeerTube to every TypeType
app: search, videos, channels, comments and trending, from the instances the admin of a TypeType server chooses.
Each instance also shows the videos it federates from other instances.

## Install

On a TypeType server, open the admin page **Plugins**, find PeerTube in the official catalog and install it. The
server shows the hosts the plugin needs before it runs:

- requests go only to the instances listed in the **Instances** setting;
- video, image and caption files may come from any public host, because a federated video is served by the
  instance it was published on. The server fetches them itself through its media proxy.

Change the **Instances** setting to use other instances. Adding an instance asks for the approval again.

## Build

```sh
rustup target add wasm32-unknown-unknown
cargo test
cargo build --release --target wasm32-unknown-unknown
```

The plugin is `target/wasm32-unknown-unknown/release/typetype_plugin_peertube.wasm`. Check it with the same engine
and limits as the server:

```sh
typetype-plugin validate typetype_plugin_peertube.wasm
typetype-plugin test typetype_plugin_peertube.wasm
typetype-plugin run typetype_plugin_peertube.wasm search "linux"
```

`typetype-plugin` is built from `cmd/typetype-plugin` in TypeType-Server-Go.

## Releases

A tag `v<version>` matching `Cargo.toml` builds the plugin, runs the manifest tests, attests the build on GitHub and
publishes `peertube.wasm` in a release.

## License

[AGPL-3.0-only](LICENSE), like the TypeType server it runs in. If you run a modified version of this
plugin for the users of your instance, share its source with them.
