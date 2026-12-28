# Katz-box Product Roadmap

Last updated: 2026-12-28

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
- [ ] Creator analytics dashboard
- [ ] Scheduled publishing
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
- [ ] Generate HLS for existing videos that only have MP4
- [ ] Subtitle upload and management
- [ ] Subtitle selection and display
- [ ] Multiple audio-track support
- [ ] Audio-language selection
- [ ] Balanced volume / loudness normalization
- [ ] Voice boost
- [ ] Improve streaming recovery and playback monitoring

## Phase 3 — Livestreaming

- [ ] Broadcast creation and scheduling
- [ ] Secure stream keys
- [ ] RTMP or equivalent stream ingest
- [ ] Live transcoding and adaptive playback
- [ ] Live chat
- [ ] Chat moderation tools
- [ ] Live viewer counts
- [ ] Live channel status
- [ ] Live discovery
- [ ] Live notifications
- [ ] Broadcast recording
- [ ] Automatic replay publishing
- [ ] Archived broadcasts in creator channels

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
- [ ] Release scheduling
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
- [~] Notifications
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
- [ ] Automated API and integration tests
- [ ] Automated video-processing tests
- [ ] HLS playback and quality-switching tests
- [ ] Database backup and restore procedures
- [ ] Storage quotas and cleanup policies
- [ ] Background job monitoring and retry handling
- [ ] Error reporting and service health monitoring
- [ ] Performance and load testing
- [ ] Production deployment configuration
- [ ] Privacy, copyright and moderation workflows

---

## Current Development Priority

1. Subtitle upload, storage and playback.
2. Multiple audio tracks and language selection.
3. Balanced volume and voice boost.
4. HLS backfill for existing processed videos.
5. Automated streaming regression tests.
6. Livestreaming foundation.

## Implementation Notes

- Every registered user has one creator channel.
- A music artist profile is optional and belongs to the same user.
- Audio releases, regular videos and music videos are separate content types.
- Playlists can contain music, videos, music videos or a mixture.
- New video processing should preserve MP4 playback as a fallback.
- Private content must remain protected across every streaming endpoint.
- Features marked implemented should still receive regression tests before production.
