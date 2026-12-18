cask "mahzen" do
  # Set by the release workflow (scripts/update-cask.sh) for every new version.
  version "0.3.0"
  sha256 "f007ba00294f1fc2626363c51878dbc040ba86b44b6b7361f25b406c3d306cf3"

  url "https://github.com/crazymesut/mahzen/releases/download/v#{version}/Mahzen-macos.zip"
  name "Mahzen"
  desc "Docker engine and containers from the menu bar"
  homepage "https://github.com/crazymesut/mahzen"

  # Mahzen updates itself from GitHub releases; Homebrew leaves upgrades to it.
  auto_updates true
  depends_on :macos

  app "Mahzen.app"

  # The app is signed ad hoc, not notarized: clear the quarantine flag so it opens.
  # Homebrew runs this only after the download matched the sha256 above.
  postflight_steps do
    run "/usr/bin/xattr", args: ["-dr", "com.apple.quarantine", "{{appdir}}/Mahzen.app"]
  end

  uninstall quit: "net.mesutkurt.mahzen"

  zap trash: [
    "~/Library/Application Support/net.mesutkurt.mahzen",
    "~/Library/Caches/net.mesutkurt.mahzen",
    "~/Library/LaunchAgents/Mahzen.plist",
    "~/Library/WebKit/net.mesutkurt.mahzen",
  ]
end
