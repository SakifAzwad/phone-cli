class PhoneCli < Formula
  desc "Unified zero-LLM-key CLI and MCP server for iPhone and Android"
  homepage "https://github.com/lusor-ai/phone-cli"
  version "0.7.12"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/lusor-ai/phone-cli/releases/download/v#{version}/phone-cli-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "18145bfa2072630be68abd5a9fccd074c3f652e998d86316c12709177105d574"
    else
      url "https://github.com/lusor-ai/phone-cli/releases/download/v#{version}/phone-cli-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "779cf4d7ec21354ef8385fae52279437afe9e797562710804285f6bd6603c512"
    end
  end

  on_linux do
    depends_on arch: :x86_64
    url "https://github.com/lusor-ai/phone-cli/releases/download/v#{version}/phone-cli-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "9ecef6b6f27e99dbf6cc3a721eb0bfc20e40f868457f8fc8c11b0a5501118f83"
  end

  def install
    bin.install "phone"
    bin.install_symlink "phone" => "phone-cli"
    (bin/"android-engine").install "android-engine/classes.dex" if File.file?("android-engine/classes.dex")
  end

  test do
    assert_match "phone-cli #{version}", shell_output("#{bin}/phone --version")
  end
end
