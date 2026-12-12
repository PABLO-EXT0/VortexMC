//! Port of test_downloader.py.


// --- test_hardening.py: downloads -----------------------------------------------------------------------------------

#[test]
fn trusted_sites_and_refusals() {
    use vx_net::hosts::*;
    for u in [
        "https://piston-meta.mojang.com/x",
        "https://cdn.modrinth.com/data/x.jar",
        "https://edge.forgecdn.net/f",
        "https://github.com/adoptium/x",
        "https://objects.githubusercontent.com/x",
        "https://maven.fabricmc.net/x",
    ] {
        assert!(trusted_url(u).is_ok(), "{u}");
    }
    for u in [
        "https://evil.example/x",
        "https://mojang.com.evil.example/x",
        "ftp://mojang.com/x",
        "file:///etc/passwd",
        "",
        "https://xmojang.com/",
    ] {
        assert!(trusted_url(u).is_err(), "{u}");
    }
    assert_eq!(
        trusted_url("http://libraries.minecraft.net/a.jar").unwrap(),
        "https://libraries.minecraft.net/a.jar"
    );
    assert!(auth_url("https://login.live.com/oauth20_token.srf").is_ok());
    for u in [
        "https://login.live.com:8443/x",
        "https://user@login.live.com/x",
        "http://login.live.com/x",
        "https://live.com/x",
    ] {
        assert!(auth_url(u).is_err(), "{u}");
    }
    assert!(ely_auth_url("https://authserver.ely.by/auth/authenticate").is_ok());
    assert!(ely_auth_url("https://ely.by/x").is_err());
    assert!(
        sign_in_page("https://www.microsoft.com/link")
            && !sign_in_page("https://evil.example/")
            && !sign_in_page("https://u@live.com/")
    );
}

