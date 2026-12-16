class Shiki < Formula
  desc "TUI note-taking app with a Yazi-inspired three-pane layout and git-backed notebooks"
  homepage "https://github.com/sazardev/shiki"
  version "0.11.2"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/sazardev/shiki/releases/download/v0.11.2/shiki-v0.11.2-aarch64-apple-darwin.tar.gz"
      sha256 "2ff4f3296c43d1832e7076ac6d251edc51e825a28ab3dcc2720caa3ecc204f33"
    end
    on_intel do
      url "https://github.com/sazardev/shiki/releases/download/v0.11.2/shiki-v0.11.2-x86_64-apple-darwin.tar.gz"
      sha256 "21c082d28b2307efb6158b37e4fa967acbd275bfc2a40aa1a0c1f0e12a221346"
    end
  end

  def install
    bin.install "shiki", "shiki-mcp"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/shiki --version")
    assert_match version.to_s, shell_output("#{bin}/shiki-mcp --version")
  end
end
