use media_core::parse_snapshot;

const SAMPLE: &str = "Media button session is com.netease.cloudmusic/MediaSession/25 (userId=0)
    MediaSession com.netease.cloudmusic/MediaSession/25 (userId=0)
      package=com.netease.cloudmusic
      active=true
      state=PlaybackState {state=PLAYING(3), position=1000, buffered position=0, speed=1.0, updated=1000, actions=822, custom actions=[Action:mName='like, mIcon=2131239498, mExtras=null}, Action:mName='收藏, mIcon=2131239357, mExtras=null}], active item id=-1, error=null}
      metadata: size=11, description=Song, Artist, null
";

#[test]
fn netease_like_state_from_custom_action_icons() {
    let liked = parse_snapshot(SAMPLE);
    assert_eq!(liked.now.liked, Some(true));

    let unliked = parse_snapshot(&SAMPLE.replace("2131239498", "2131239496"));
    assert_eq!(unliked.now.liked, Some(false));

    let unknown = parse_snapshot(&SAMPLE.replace("2131239498", "999"));
    assert_eq!(unknown.now.liked, None);

    let other_app = parse_snapshot(&SAMPLE.replace("com.netease.cloudmusic", "com.example.player"));
    assert_eq!(other_app.now.liked, None);
}
