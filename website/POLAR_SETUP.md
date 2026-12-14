# Polar.sh + Website Launch Guide ($2 One-Time Download)

## 1. Build Windows & Linux installers with GitHub Actions
1. Push this repo to GitHub.
2. Open the **Actions** tab and run **Build Mello (Windows & Linux)** (or push to `main`).
3. When both jobs finish, download the two workflow artifacts:
   - `mello-windows-installers` → contains `.exe` (NSIS setup) and `.msi`
   - `mello-linux-packages` → contains `.AppImage` and `.deb`

> Tip: Test the Windows `.exe` on a Windows 10/11 PC or VM before publishing so you can verify tray icon, top-center placement, volume, and app launcher behavior.

## 2. Configure your $2 One-Time Product on Polar.sh
1. In Polar Dashboard → **Products** → **New Product**:
   - **Name**: `Mello Desktop`
   - **Pricing**: **One-time purchase** → `$2.00`
2. Under **Benefits** → add **File Downloads**:
   - Upload the Windows installer (`Mello_0.1.0_x64-setup.exe` and/or `.msi`)
   - Upload the Linux package (`Mello_0.1.0_amd64.AppImage` and/or `.deb`)
   - Putting both OS binaries in the same product lets every buyer download whichever OS they use (or both) right after checkout.
3. Go to **Checkout Links** → create a Checkout Link for `Mello Desktop` and copy the `https://buy.polar.sh/...` URL.
4. Check **Finance / Payouts** in Polar to confirm your payout country & method are verified before sharing the link publicly.

## 3. Connect the OS-detecting website
1. Open `website/index.html`.
2. Replace `POLAR_CHECKOUT_URL` with your `https://buy.polar.sh/...` link.
3. Host `website/index.html` for free on **Cloudflare Pages**, **Vercel**, **Netlify**, or **GitHub Pages**.
4. Visitors on Windows automatically see **Get Mello for Windows — $2 once**, and visitors on Linux see **Get Mello for Linux — $2 once** (with a toggle to switch OS manually).
