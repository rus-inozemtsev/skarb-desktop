/**
 * Prepares the files of a GitHub release.
 *
 * - notarizes the disk image and staples the ticket to it
 * - copies the disk image under a name that does not depend on the version
 *
 * @see https://developer.apple.com/documentation/security/customizing-the-notarization-workflow
 * @see https://bun.sh/docs/runtime/shell
 */
import { $ } from "bun";
import { version } from "../package.json";

const BUNDLE_DIR = "src-tauri/target/release/bundle";
const UPLOAD_DIR = "src-tauri/target/release/upload";

const diskImage = `${BUNDLE_DIR}/dmg/Skarb_${version}_aarch64.dmg`;

const { APPLE_API_KEY_PATH, APPLE_API_KEY, APPLE_API_ISSUER } = process.env;
await $`xcrun notarytool submit ${diskImage} --key ${APPLE_API_KEY_PATH} --key-id ${APPLE_API_KEY} --issuer ${APPLE_API_ISSUER} --wait`;
await $`xcrun stapler staple ${diskImage}`;

await $`rm -rf ${UPLOAD_DIR} && mkdir -p ${UPLOAD_DIR}`;
await $`cp ${diskImage} ${UPLOAD_DIR}/skarb_aarch64.dmg`;
