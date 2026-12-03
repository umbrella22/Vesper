use std::path::Path;
use std::process::Command;

use player_plugin::{
    AssemblyMode, CompletedContentFormat, CompletedDownloadInfo, CompletedStream,
    PostDownloadProcessor, ProcessorProgress, StreamKind,
};
use vesper_remux_ffmpeg::FfmpegRemuxProcessor;

struct Progress;
impl ProcessorProgress for Progress {
    fn on_progress(&self, _: f32) {}
}

fn run(command: &mut Command) -> Vec<u8> {
    let output = command.output().expect("start media tool");
    assert!(
        output.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn physical_packet_order(path: &Path) -> Vec<usize> {
    let output = run(Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "packet=stream_index,pos",
            "-of",
            "json",
        ])
        .arg(path));
    let report: serde_json::Value = serde_json::from_slice(&output).unwrap();
    let mut packets: Vec<_> = report["packets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|packet| {
            (
                packet["pos"].as_str().unwrap().parse::<u64>().unwrap(),
                packet["stream_index"].as_u64().unwrap() as usize,
            )
        })
        .collect();
    packets.sort_unstable_by_key(|packet| packet.0);
    packets.into_iter().map(|(_, stream)| stream).collect()
}

#[test]
#[ignore = "requires ffmpeg and ffprobe executables with H.264/AAC support"]
fn separate_tracks_remain_interleaved_on_disk_in_mp4_and_mkv() {
    let temp = tempfile::tempdir().unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/media/device-720p-h264-aac.m4v");
    let video = temp.path().join("video.mp4");
    let audio = temp.path().join("audio.m4a");
    run(Command::new("ffmpeg")
        .args(["-v", "error", "-stream_loop", "1", "-i"])
        .arg(fixture)
        .args(["-map", "0:v:0", "-c", "copy", "-t", "40"])
        .arg(&video)
        .args(["-map", "0:a:0", "-c", "copy", "-t", "40"])
        .arg(&audio));
    let expected_counts = [
        physical_packet_order(&video).len(),
        physical_packet_order(&audio).len(),
    ];
    let streams: Vec<_> = [(StreamKind::Video, video), (StreamKind::Audio, audio)]
        .into_iter()
        .map(|(kind, path)| CompletedStream {
            kind,
            content_format: CompletedContentFormat::SingleFile { path },
            stream_id: None,
            language: None,
            codec: None,
            label: None,
            metadata: Default::default(),
            quality_rank: None,
        })
        .collect();
    let input = CompletedDownloadInfo {
        asset_id: "interleaving".into(),
        task_id: None,
        content_format: streams[0].content_format.clone(),
        metadata: Default::default(),
        streams,
        assembly_mode: AssemblyMode::SeparateAudioVideo,
    };
    for extension in ["mp4", "mkv"] {
        let output = temp.path().join(format!("assembled.{extension}"));
        FfmpegRemuxProcessor::new()
            .assemble(&input, &output, &Progress)
            .unwrap();
        let order = physical_packet_order(&output);
        let counts = [0, 1].map(|stream| order.iter().filter(|idx| **idx == stream).count());
        assert_eq!(counts, expected_counts);
        let mut runs = order.chunk_by(|a, b| a == b);
        let first_run = runs.next().unwrap().len();
        let longest = runs.map(<[_]>::len).max().unwrap().max(first_run);
        eprintln!("{extension}: {counts:?} packets, first run {first_run}, longest run {longest}");
        // At 30 fps and 48 kHz AAC, a run of eight packets already allows for muxer grouping.
        assert!(
            longest <= 8,
            "{extension} has {longest} consecutive packets of one track"
        );
        run(Command::new("ffmpeg")
            .args(["-v", "error", "-xerror", "-i"])
            .arg(&output)
            .args(["-map", "0:v:0", "-map", "0:a:0", "-f", "null", "-"]));
    }
}
