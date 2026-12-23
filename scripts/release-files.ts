/**
 * Prepares the files of a GitHub release.
 *
 * - notarizes the disk image and staples the ticket to it
 * - copies the disk image under a name that does not depend on the version
 * - copies the update archive
 * - writes the update manifest with the version, the address and the signature of the archive
 *
 * @see https://v2.tauri.app/plugin/updater/#static-json-file
 * @see https://developer.apple.com/documentation/security/customizing-the-notarization-workflow
 * @see https://bun.sh/docs/runtime/shell
 * @see https://bun.sh/docs/runtime/file-io
 */
import { $ } from "bun";
import { version } from "../package.json";

const BUNDLE_DIR = "src-tauri/target/release/bundle";
const UPLOAD_DIR = "src-tauri/target/release/upload";
const DOWNLOAD_URL =
  "https://github.com/rus-inozemtsev/skarb-desktop/releases/download";

const diskImage = `${BUNDLE_DIR}/dmg/Skarb_${version}_aarch64.dmg`;
const archive = `${BUNDLE_DIR}/macos/Skarb.app.tar.gz`;
const archiveName = `skarb_${version}_aarch64.app.tar.gz`;

const { APPLE_API_KEY_PATH, APPLE_API_KEY, APPLE_API_ISSUER } = process.env;
await $`xcrun notarytool submit ${diskImage} --key ${APPLE_API_KEY_PATH} --key-id ${APPLE_API_KEY} --issuer ${APPLE_API_ISSUER} --wait`;
await $`xcrun stapler staple ${diskImage}`;

await $`rm -rf ${UPLOAD_DIR} && mkdir -p ${UPLOAD_DIR}`;
await $`cp ${diskImage} ${UPLOAD_DIR}/skarb_aarch64.dmg`;
await $`cp ${archive} ${UPLOAD_DIR}/${archiveName}`;

const manifest = {
  version,
  platforms: {
    "darwin-aarch64": {
      signature: await Bun.file(`${archive}.sig`).text(),
      url: `${DOWNLOAD_URL}/v${version}/${archiveName}`,
    },
  },
};
await Bun.write(`${UPLOAD_DIR}/latest.json`, JSON.stringify(manifest, null, 2));
