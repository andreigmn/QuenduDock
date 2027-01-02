const fs = require('node:fs');
const crypto = require('node:crypto');

const version = process.env.VERSION;
if (!/^\d+\.\d+\.\d+$/.test(version)) throw Error('Invalid desktop version');
const privateKey = crypto.createPrivateKey(process.env.DESKTOP_UPDATE_KEY);
const publicKey = crypto.createPublicKey(privateKey);
const raw = publicKey.export({format: 'der', type: 'spki'}).subarray(-32);
if (publicKey.asymmetricKeyType !== 'ed25519' ||
    !raw.equals(fs.readFileSync('desktop/update.pub'))) throw Error('Wrong desktop signing key');

for (const name of fs.readdirSync('stage')) {
    if (!/^QuenduDock-(?:macOS-(?:x86_64|arm64)\.(?:zip|dmg)|(?:x86_64|aarch64)\.(?:AppImage|bin|flatpak))$/.test(name))
        throw Error('Unexpected artifact');
    const path = 'stage/' + name;
    const hash = crypto.createHash('sha256').update(fs.readFileSync(path)).digest('hex');
    const message = Buffer.from(`QuenduDock desktop-v${version} ${name} ${hash}`);
    const signature = crypto.sign(null, message, privateKey);
    if (!crypto.verify(null, message, publicKey, signature)) throw Error('Signing failed');
    fs.writeFileSync(path + '.sig', signature, {flag: 'wx'});
}
