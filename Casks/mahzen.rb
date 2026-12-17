cask "mahzen" do
  version :latest
  sha256 :no_check

  url "https://github.com/crazymesut/mahzen/releases/latest/download/Mahzen-macos.zip"
  name "Mahzen"
  desc "Docker engine and containers from the menu bar"
  homepage "https://github.com/crazymesut/mahzen"

  # Mahzen updates itself from GitHub releases; Homebrew leaves upgrades to it.
  auto_updates true
  depends_on macos: ">= :big_sur"

  app "Mahzen.app"

  # The app is signed ad hoc, not notarized: clear the quarantine flag so it opens.
  postflight do
    system_command "/usr/bin/xattr",
                   args: ["-dr", "com.apple.quarantine", "#{appdir}/Mahzen.app"]
  end

  uninstall quit: "net.mesutkurt.mahzen"

  zap trash: [
    "~/Library/Application Support/net.mesutkurt.mahzen",
    "~/Library/Caches/net.mesutkurt.mahzen",
    "~/Library/LaunchAgents/Mahzen.plist",
    "~/Library/WebKit/net.mesutkurt.mahzen",
  ]
end
