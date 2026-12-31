cask "mahzen" do
  # Set by the release workflow (scripts/update-cask.sh) for every new version.
  version "0.5.0"
  sha256 "e9170fb8b336e7f42a45d25899a6225fb9e6a358614c4caf35582c5bce25f54b"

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
