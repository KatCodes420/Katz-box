# Katz-box Product Roadmap

Last updated: 2026-12-29

Status meanings:
- [x] Implemented
- [~] Partially implemented or needs further integration/testing
- [ ] Planned

## Phase 1 — Creator Platform

- [x] Automatic creator identity for registered users
- [x] Creator channel and profile
- [x] Posts and creator channel sections
- [x] Creator subscriptions using the follow system
- [x] Video upload and processing
- [x] Video visibility controls
- [x] Creator video library and sorting
- [x] Shorts
- [x] Watch and Explore video feeds
- [~] Full social-feed integration for videos and music
- [x] Creator analytics dashboard
- [x] Scheduled publishing
- [ ] Creator notifications and publishing tools

## Phase 2 — Video Streaming and Player

- [x] Private video storage and upload validation
- [x] MP4 processing with FFmpeg
- [x] HLS adaptive streaming for newly processed videos
- [x] 360p, 480p, 720p and source-dependent 1080p renditions
- [x] Automatic and manual quality selection
- [x] Buffer-preserving quality switching
- [x] Bitrate measurement diagnostics
- [x] Video posters and playback
- [x] Range-based MP4 fallback
- [x] Playback speed from 0.25x to 2x
- [x] Autoplay and sleep timer
- [x] Cinema mode and background dimming
- [x] Share, download and report controls
- [x] View counting
- [x] Comments and reactions
- [x] Playlist playback queue
- [x] Generate HLS for existing videos that only have MP4
- [x] Subtitle upload and management
- [x] Subtitle selection and display
- [x] Multiple audio-track support
- [x] Audio-language selection
- [x] Balanced volume / loudness normalization
- [x] Voice boost
- [x] Improve streaming recovery and playback monitoring

## Phase 3 — Livestreaming

- [x] Broadcast creation and management
- [x] Secure stream-key generation and hashing
- [x] Stream-key rotation
- [~] RTMP ingest and MediaMTX integration
- [~] Live transcoding and adaptive playback
- [x] API-proxied HLS playback
- [x] Persistent live chat and WebSocket messaging
- [x] Chat moderation tools
- [x] Live viewer sessions and viewer counts
- [x] Live channel status and lifecycle handling
- [x] Live discovery and browsing (search, categories, sorting, pagination)
- [~] Live notifications (reminders, live-start, reschedule/cancellation alerts and preferences)
- [~] Broadcast recording and segment registration (validated callbacks, retries, disk reconciliation)
- [~] Automatic replay processing (worker heartbeat, bounded retries, creator retry control)
- [~] Archived broadcasts in creator channels
- [x] Live reactions
- [x] Watch-time activity points
- [x] Creator watching streaks
- [x] Live creator rewards and redemptions
- [~] End-to-end livestream reliability testing
- [x] Broadcast scheduling, rescheduling, and cancellation

### Livestream testing and acceptance

- [ ] OBS connection using valid stream credentials
- [ ] Invalid, rotated and revoked stream-key authentication
- [ ] End-to-end RTMP ingest to API-proxied HLS playback
- [ ] Multiple concurrent viewers and accurate viewer counts
- [ ] HLS quality switching during live playback
- [ ] Playback recovery after network interruptions
- [ ] Encoder disconnect and automatic reconnect
- [ ] Chat and reactions with multiple simultaneous viewers
- [ ] Rewards, points and creator streaks under concurrent activity
- [ ] Recording segment completion and duplicate callback handling
- [ ] Recovery from incomplete or failed recording segments
- [ ] Replay processing and publication
- [ ] Replay visibility and creator-channel archive playback
- [ ] API and MediaMTX restart recovery during broadcasts
- [ ] Authorization checks for private broadcasts and replay assets

## Phase 4 — Music Platform

- [x] Optional artist profiles associated with user accounts
- [x] Music release creation
- [x] WAV and FLAC upload
- [x] Audio processing and playback
- [x] Singles, EPs, albums and compilations
- [x] Music video uploads
- [x] Music videos linked to regular video records
- [x] Creator-channel Music section
- [ ] Lyrics and timed lyrics
- [ ] Additional release metadata and credits
- [x] Release scheduling
- [ ] Artist analytics
- [ ] Music discovery charts
- [ ] Artist and track discovery improvements

## Phase 5 — Playlists and Collections

- [x] Music playlists
- [x] Video playlists
- [x] Mixed playlists
- [x] Playlist visibility
- [x] Playlist following
- [x] Playlist item management
- [x] Playlist reordering API
- [x] Audio and video playlist playback
- [x] Previous and Next playback
- [x] Autoplay
- [x] Visible Up Next queue
- [x] Cinema mode
- [~] Playlist collaboration API
- [ ] Collaborative editing UI
- [ ] Drag-and-drop reordering
- [ ] Playlist covers
- [ ] Public playlist URLs
- [ ] Playlist discovery improvements
- [ ] Curated creator collections

## Phase 6 — Social Platform

- [~] Persistent social posts and feed
- [x] Follow relationships
- [~] Social notifications (inbox, per-user preferences, unread counts and explicit read controls)
- [~] Direct messages
- [~] Communities
- [~] Boards and saved content
- [ ] Unified sharing of posts, tracks, releases and videos
- [ ] Reposts and quote posts
- [ ] Rich media sharing in messages
- [ ] Community moderation
- [ ] Improved comment management
- [ ] Personalized discovery and recommendations

## Phase 7 — Platform Reliability and Production

- [ ] Security review of authentication and permissions
- [ ] Rate limits and abuse protection review
- [~] Automated API and integration tests
- [x] Automated video-processing tests
- [x] HLS playback and quality-switching tests
- [ ] Database backup and restore procedures
- [ ] Storage quotas and cleanup policies
- [ ] Background job monitoring and retry handling
- [ ] Error reporting and service health monitoring
- [ ] Performance and load testing
- [ ] Production deployment configuration
- [ ] Privacy, copyright and moderation workflows

---

## Current Development Priority

1. Automated API/integration tests and browser HLS playback/quality-switching regression tests.
2. Livestream recording, replay publishing and reliability.
3. Production deployment and operational hardening.

## Implementation Notes

- Every registered user has one creator channel.
- A music artist profile is optional and belongs to the same user.
- Audio releases, regular videos and music videos are separate content types.
- Playlists can contain music, videos, music videos or a mixture.
- New video processing should preserve MP4 playback as a fallback.
- The video player offers optional client-side balanced-volume compression and speech-focused voice boost; the native player volume remains the master control.
- New video processing applies FFmpeg loudnorm to generated MP4 audio and each HLS audio track; original source uploads remain unchanged.
- Adaptive HLS supports up to eight embedded audio tracks with language and title metadata. HLS.js allows manual selection; native HLS is browser-managed and MP4 fallback uses the default audio track.
- Subtitle uploads accept WebVTT and SubRip; SRT files are validated and converted to WebVTT for browser playback.
- Private content must remain protected across every streaming endpoint.
- Features marked implemented should still receive regression tests before production.
- Uploaded-video and livestream HLS players use bounded network/media recovery and prolonged-buffering watchdogs; browser fault-injection verification remains outstanding.
