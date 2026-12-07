class Shiki < Formula
  desc "TUI note-taking app with a Yazi-inspired three-pane layout and git-backed notebooks"
  homepage "https://github.com/sazardev/shiki"
  version "0.11.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/sazardev/shiki/releases/download/v0.11.1/shiki-v0.11.1-aarch64-apple-darwin.tar.gz"
      sha256 "eb581c37d9ca6f4151b5c174957906fba6848f4f0c75d962c8b419f371557b90"
    end
    on_intel do
      url "https://github.com/sazardev/shiki/releases/download/v0.11.1/shiki-v0.11.1-x86_64-apple-darwin.tar.gz"
      sha256 "9fac01011f9b036544e28a8415a51d5a550ebda16482734cd6aa565b45946293"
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
