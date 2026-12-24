/**
 * Prepares the files of a GitHub release.
 *
 * - replaces the icon of the volume with an empty one, so that the window of the disk image shows only the name
 * - signs the disk image again
 * - notarizes the disk image and staples the ticket to it
 * - copies the disk image under a name that does not depend on the version
 * - copies the update archive
 * - writes the update manifest with the version, the address and the signature of the archive
 *
 * @see https://v2.tauri.app/plugin/updater/#static-json-file
 * @see https://ss64.com/mac/hdiutil.html
 * @see https://developer.apple.com/documentation/security/customizing-the-notarization-workflow
 * @see https://bun.sh/docs/runtime/shell
 * @see https://bun.sh/docs/runtime/file-io
 */
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { $ } from "bun";
import { version } from "../package.json";

const BUNDLE_DIR = "src-tauri/target/release/bundle";
const UPLOAD_DIR = "src-tauri/target/release/upload";

/** Transparent icon for the volume of the disk image. */
const VOLUME_ICON = "src-tauri/icons/volume.icns";

const DOWNLOAD_URL =
  "https://github.com/rus-inozemtsev/skarb-desktop/releases/download";

const diskImage = `${BUNDLE_DIR}/dmg/Skarb_${version}_aarch64.dmg`;
const archive = `${BUNDLE_DIR}/macos/Skarb.app.tar.gz`;
const archiveName = `skarb_${version}_aarch64.app.tar.gz`;

const {
  APPLE_API_KEY_PATH,
  APPLE_API_KEY,
  APPLE_API_ISSUER,
  APPLE_SIGNING_IDENTITY,
} = process.env;

const workDir = await mkdtemp(join(tmpdir(), "skarb-"));
const editable = join(workDir, "editable.dmg");
const volume = join(workDir, "volume");
await $`hdiutil convert ${diskImage} -format UDRW -o ${editable} -quiet`;
await $`hdiutil attach ${editable} -mountpoint ${volume} -nobrowse -noautoopen -quiet`;
try {
  await $`cp ${VOLUME_ICON} ${volume}/.VolumeIcon.icns`;
} finally {
  await $`hdiutil detach ${volume} -quiet`;
}
await $`hdiutil convert ${editable} -format UDZO -imagekey zlib-level=9 -ov -o ${diskImage} -quiet`;
await $`codesign --force --timestamp --sign ${APPLE_SIGNING_IDENTITY} ${diskImage}`;
await rm(workDir, { recursive: true });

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
