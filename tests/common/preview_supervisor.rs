use super::*;

fn sleeper() -> Child {
    Command::new("/bin/sleep")
        .arg("60")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap()
}

async fn alive(pid: u32) -> bool {
    Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .await
        .unwrap()
        .success()
}

#[tokio::test]
async fn timed_out_generator_is_killed_and_reaped() {
    let child = sleeper();
    let pid = child.id().unwrap();
    let input = tempfile::tempfile().unwrap();
    assert_eq!(
        supervise(input, child, Duration::from_millis(50)).await,
        Err(StatusCode::GATEWAY_TIMEOUT)
    );
    assert!(!alive(pid).await);
}

#[tokio::test]
async fn cancelled_generation_drops_and_kills_only_its_child() {
    let child = sleeper();
    let pid = child.id().unwrap();
    let input = tempfile::tempfile().unwrap();
    let running = tokio::spawn(supervise(input, child, Duration::from_secs(60)));
    tokio::task::yield_now().await;
    running.abort();
    let _ = running.await;
    tokio::time::timeout(Duration::from_secs(3), async {
        while alive(pid).await {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn saturated_generator_rejects_without_queueing_input() {
    let generator = Generator::default();
    let _permit = generator.0.acquire().await.unwrap();
    assert_eq!(
        generator
            .generate(tempfile::tempfile().unwrap(), Kind::Image)
            .await,
        Err(StatusCode::SERVICE_UNAVAILABLE)
    );
}
