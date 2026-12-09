// =============================================================================
// Global Multi-Agent Chat & Tool-Call System — gRPC IPC Contract (v1)
// Transport: HTTP/2 over Unix Domain Sockets (macOS/Linux) or 127.0.0.1 (Win)
// Governed by: agents.md, production.md, security.md, database.md
// =============================================================================

syntax = "proto3";

package globalchat.v1;

// =============================================================================
// 1. Canonical Enums (1:1 aligned with SQLite CHECK constraints in database.md)
// =============================================================================

enum PrincipalType {
  PRINCIPAL_TYPE_UNSPECIFIED = 0;
  PRINCIPAL_TYPE_HUMAN = 1;
  PRINCIPAL_TYPE_PRIMARY_AI = 2;
  PRINCIPAL_TYPE_EXTERNAL_AGENT = 3;
  PRINCIPAL_TYPE_SYSTEM = 4;
}

enum RoomKind {
  ROOM_KIND_UNSPECIFIED = 0;
  ROOM_KIND_DIRECT = 1;
  ROOM_KIND_MULTI_AGENT = 2;
  ROOM_KIND_GLOBAL_CHANNEL = 3;
}

enum RoomRole {
  ROOM_ROLE_UNSPECIFIED = 0;
  ROOM_ROLE_OWNER = 1;
  ROOM_ROLE_MODERATOR = 2;
  ROOM_ROLE_MEMBER = 3;
  ROOM_ROLE_OBSERVER = 4;
}

enum MessageKind {
  MESSAGE_KIND_UNSPECIFIED = 0;
  MESSAGE_KIND_TEXT = 1;
  MESSAGE_KIND_TOOL_BUNDLE = 2;
  MESSAGE_KIND_MEDIA = 3;
  MESSAGE_KIND_SYSTEM_EVENT = 4;
}

enum MessageStatus {
  MESSAGE_STATUS_UNSPECIFIED = 0;
  MESSAGE_STATUS_STREAMING = 1;
  MESSAGE_STATUS_COMPLETED = 2;
  MESSAGE_STATUS_INTERRUPTED = 3;
  MESSAGE_STATUS_FAILED = 4;
}

enum ToolRiskTier {
  TOOL_RISK_TIER_UNSPECIFIED = 0;
  TOOL_RISK_TIER_0_READ_SAFE = 1;
  TOOL_RISK_TIER_1_MUTATING = 2;
  TOOL_RISK_TIER_2_PRIVILEGED = 3;
}

enum ToolCallState {
  TOOL_CALL_STATE_UNSPECIFIED = 0;
  TOOL_CALL_STATE_REQUESTED = 1;
  TOOL_CALL_STATE_VALIDATED = 2;
  TOOL_CALL_STATE_AWAITING_HUMAN_APPROVAL = 3;
  TOOL_CALL_STATE_RUNNING = 4;
  TOOL_CALL_STATE_COMPLETED = 5;
  TOOL_CALL_STATE_FAILED = 6;
  TOOL_CALL_STATE_DENIED = 7;
  TOOL_CALL_STATE_TIMED_OUT = 8;
  TOOL_CALL_STATE_CANCELLED = 9;
}

enum ApprovalDecision {
  APPROVAL_DECISION_UNSPECIFIED = 0;
  APPROVAL_DECISION_APPROVED = 1;
  APPROVAL_DECISION_DENIED = 2;
  APPROVAL_DECISION_APPROVED_SESSION = 3;
}

enum MediaKind {
  MEDIA_KIND_UNSPECIFIED = 0;
  MEDIA_KIND_IMAGE = 1;
  MEDIA_KIND_VIDEO_FRAME = 2;
  MEDIA_KIND_AUDIO = 3;
  MEDIA_KIND_ATTACHMENT = 4;
  MEDIA_KIND_TOOL_ARTIFACT = 5;
}

enum AgentRuntimeStatus {
  AGENT_RUNTIME_STATUS_UNSPECIFIED = 0;
  AGENT_RUNTIME_STATUS_IDLE = 1;
  AGENT_RUNTIME_STATUS_THINKING = 2;
  AGENT_RUNTIME_STATUS_STREAMING = 3;
  AGENT_RUNTIME_STATUS_WAITING_ON_TOOL = 4;
  AGENT_RUNTIME_STATUS_CIRCUIT_OPEN = 5;
  AGENT_RUNTIME_STATUS_ERROR = 6;
}

// =============================================================================
// 2. Core Domain Records (Mirrors database.md SQLite STRICT tables)
// =============================================================================

message Participant {
  string id = 1;                           // UUIDv7
  PrincipalType principal_type = 2;
  string display_name = 3;
  string handle = 4;                       // e.g. "@user", "@core-ai"
  string provider_kind = 5;                // e.g. "LOCAL", "GEMINI", "MCP"
  string model_identifier = 6;
  repeated string tool_allowlist = 7;
  bool is_active = 8;
  int64 created_at_ms = 9;
  int64 updated_at_ms = 10;
}

message Room {
  string id = 1;                           // UUIDv7
  string title = 2;
  RoomKind room_kind = 3;
  uint32 max_consecutive_agent_hops = 4;
  uint32 max_tool_calls_per_turn = 5;
  bool is_archived = 6;
  string metadata_json = 7;
  int64 created_at_ms = 8;
  int64 updated_at_ms = 9;
}

// Lightweight pointer to Local Filesystem content-addressed blob store.
// Heavy binaries NEVER travel inside chat messages (see production.md & database.md).
message MediaRef {
  string attachment_id = 1;                // message_media.id (optional until linked)
  string sha256 = 2;                       // 64-char lowercase hex
  string rel_path = 3;                     // Strictly "blobs/<prefix>/<sha256>"
  string mime_type = 4;
  uint64 byte_size = 5;
  uint32 width = 6;
  uint32 height = 7;
  uint64 duration_ms = 8;
  MediaKind media_kind = 9;
  string display_filename = 10;            // Inert display label only (security.md)
  int32 sort_order = 11;
}

message ToolCallRecord {
  string id = 1;                           // UUIDv7
  string room_id = 2;
  string message_id = 3;
  string caller_id = 4;
  string tool_name = 5;
  ToolRiskTier risk_tier = 6;
  ToolCallState state = 7;
  string args_json = 8;                    // Canonical JSON arguments
  string args_sha256 = 9;                  // Bound hash required for HITL approval
  string output_json = 10;                 // Populated on completion
  string error_json = 11;                  // Populated on failure/timeout/denial
  optional int32 exit_code = 12;
  optional int64 duration_ms = 13;
  string trace_id = 14;
  int64 requested_at_ms = 15;
  optional int64 started_at_ms = 16;
  optional int64 finished_at_ms = 17;
  repeated MediaRef media_artifacts = 18;
}

message MessageRecord {
  string id = 1;                           // UUIDv7
  string room_id = 2;
  int64 room_seq = 3;                      // Monotonic per room for GPUI list()
  string sender_id = 4;
  PrincipalType sender_type = 5;           // Immutable provenance snapshot
  string parent_message_id = 6;
  MessageKind message_kind = 7;
  MessageStatus status = 8;
  string content_text = 9;
  string metadata_json = 10;
  string trace_id = 11;
  int64 created_at_ms = 12;
  int64 updated_at_ms = 13;
  repeated ToolCallRecord tool_calls = 14;
  repeated MediaRef media = 15;
}

// =============================================================================
// 3. Handshake, Room Management, Pagination & FTS5 Search RPCs
// =============================================================================

message HandshakeRequest {
  uint32 client_protocol_version = 1;      // Currently 1
  string client_build = 2;                 // e.g. "gpui-frontend/0.1.0"
}

message HandshakeResponse {
  uint32 server_protocol_version = 1;
  uint32 db_schema_version = 2;
  uint64 max_message_bytes = 3;            // e.g. 8388608 (8 MiB)
  string blob_store_root = 4;              // Verified user-private local path for read-only GPUI texture decode
}

message ListRoomsRequest {
  bool include_archived = 1;
}

message ListRoomsResponse {
  repeated Room rooms = 1;
}

message CreateRoomRequest {
  string title = 1;
  RoomKind room_kind = 2;
  repeated string participant_ids = 3;
  optional uint32 max_consecutive_agent_hops = 4;
  optional uint32 max_tool_calls_per_turn = 5;
}

message CreateRoomResponse {
  Room room = 1;
}

message ListParticipantsRequest {
  string room_id = 1;                      // Empty = list all global participants
}

message ListParticipantsResponse {
  repeated Participant participants = 1;
}

// Cursor-based pagination over room_seq (never OFFSET) for GPUI virtualized list().
message FetchMessagesRequest {
  string room_id = 1;
  optional int64 before_room_seq = 2;      // Omit for latest page
  uint32 limit = 3;                        // Server clamps to e.g. [1..200]
}

message FetchMessagesResponse {
  repeated MessageRecord messages = 1;     // Ordered ascending by room_seq for UI insertion
  bool has_more = 2;
}

message SearchMessagesRequest {
  string query = 1;                        // Parameterized FTS5 MATCH query
  optional string room_id = 2;
  uint32 limit = 3;                        // Server clamps to e.g. [1..100]
}

message SearchHit {
  string message_id = 1;
  string room_id = 2;
  int64 room_seq = 3;
  string sender_id = 4;
  string snippet = 5;
}

message SearchMessagesResponse {
  repeated SearchHit hits = 1;
}

// =============================================================================
// 4. HITL Tool Approval, Kill-Switch & Chunked Media Ingestion RPCs
// =============================================================================

message SubmitToolApprovalRequest {
  string tool_call_id = 1;
  string args_sha256 = 2;                  // MUST match persisted tool_calls.args_sha256 (security.md)
  ApprovalDecision decision = 3;
  string reason = 4;
}

message SubmitToolApprovalResponse {
  ToolCallRecord updated_tool_call = 1;
}

message EmergencyStopAllRequest {
  optional string room_id = 1;             // Empty = halt all rooms, agents, and tool subprocesses globally
  string reason = 2;
}

message EmergencyStopAllResponse {
  uint32 cancelled_streams = 1;
  uint32 terminated_tool_calls = 2;
}

message IngestMediaMetadata {
  string mime_type = 1;
  MediaKind media_kind = 2;
  string display_filename = 3;             // Stored only as inert SQLite label
  uint64 expected_byte_size = 4;
}

message IngestMediaChunk {
  oneof payload {
    IngestMediaMetadata metadata = 1;      // MUST be sent as first chunk
    bytes data = 2;                        // Bounded chunks (e.g. 64 KiB - 256 KiB)
  }
}

message IngestMediaResponse {
  MediaRef media_ref = 1;
}

// =============================================================================
// 5. Real-Time Bi-Directional Streaming Events (GPUI <-> Python asyncio)
// =============================================================================

message SubscribeRoomCommand {
  string room_id = 1;
  optional int64 resume_after_room_seq = 2; // Reconnect replay cursor
}

message SendHumanMessageCommand {
  string client_nonce = 1;                 // Idempotency key for GPUI optimistic UI
  string room_id = 2;
  string content_text = 3;
  string parent_message_id = 4;
  repeated string target_agent_ids = 5;    // Optional explicit routing mentions
  repeated MediaRef attached_media = 6;
}

message CancelToolCallCommand {
  string tool_call_id = 1;
  string reason = 2;
}

message ClientStreamEvent {
  string trace_id = 1;
  oneof event {
    SubscribeRoomCommand subscribe_room = 2;
    SendHumanMessageCommand send_message = 3;
    SubmitToolApprovalRequest tool_approval = 4;
    CancelToolCallCommand cancel_tool_call = 5;
    EmergencyStopAllRequest emergency_stop = 6;
  }
}

message TextDeltaEvent {
  string room_id = 1;
  string message_id = 2;
  int64 room_seq = 3;
  uint64 chunk_index = 4;
  string delta_text = 5;
}

message ToolCallOutputDeltaEvent {
  string room_id = 1;
  string tool_call_id = 2;
  uint64 chunk_index = 3;
  string stream_name = 4;                  // "stdout", "stderr", or "structured_log"
  string delta_text = 5;
}

message AgentStatusEvent {
  string room_id = 1;
  string participant_id = 2;
  AgentRuntimeStatus status = 3;
  string detail = 4;
  int64 timestamp_ms = 5;
}

message StreamErrorEvent {
  string code = 1;
  string message = 2;
  string related_id = 3;                   // Optional client_nonce, message_id, or tool_call_id
}

message ServerStreamEvent {
  string trace_id = 1;
  int64 server_timestamp_ms = 2;
  oneof event {
    MessageRecord message_created = 3;
    TextDeltaEvent text_delta = 4;
    MessageRecord message_finalized = 5;
    ToolCallRecord tool_call_updated = 6;
    ToolCallOutputDeltaEvent tool_output_delta = 7;
    AgentStatusEvent agent_status = 8;
    StreamErrorEvent error = 9;
  }
}

// =============================================================================
// 6. Primary gRPC Service Definition
// =============================================================================

service ChatOrchestrator {
  // Protocol & schema compatibility check on startup
  rpc Handshake(HandshakeRequest) returns (HandshakeResponse);

  // Room & participant queries
  rpc ListRooms(ListRoomsRequest) returns (ListRoomsResponse);
  rpc CreateRoom(CreateRoomRequest) returns (CreateRoomResponse);
  rpc ListParticipants(ListParticipantsRequest) returns (ListParticipantsResponse);

  // History pagination & FTS5 search
  rpc FetchMessages(FetchMessagesRequest) returns (FetchMessagesResponse);
  rpc SearchMessages(SearchMessagesRequest) returns (SearchMessagesResponse);

  // Real-time multi-agent chat + tool-call bi-directional stream
  rpc StreamEvents(stream ClientStreamEvent) returns (stream ServerStreamEvent);

  // Dedicated idempotent HITL approval & global kill-switch RPCs
  rpc SubmitToolApproval(SubmitToolApprovalRequest) returns (SubmitToolApprovalResponse);
  rpc EmergencyStopAll(EmergencyStopAllRequest) returns (EmergencyStopAllResponse);

  // Streaming upload into the content-addressed Local Filesystem blob store
  rpc IngestMedia(stream IngestMediaChunk) returns (IngestMediaResponse);
}