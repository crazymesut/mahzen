cask "mahzen" do
  # Set by the release workflow (scripts/update-cask.sh) for every new version.
  version "0.2.0"
  sha256 "3d2c91d56bc6875d0795d196edc0c01f969b5543660d8b36d188b9975a61d978"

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
