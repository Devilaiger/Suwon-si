use serde::{Deserialize, Serialize};
use crate::local_models::LocalModelProfile;
use crate::types::{ComposerAttachment, UiParticipant};
use crate::webview::ProviderType;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CapabilityState {
    Supported,
    PreprocessedSupported,
    Unsupported,
    Unknown,
    RequiresVerification,
    ProviderBlocked,
}

impl CapabilityState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Supported => "Supported",
            Self::PreprocessedSupported => "Preprocessed",
            Self::Unsupported => "Unsupported",
            Self::Unknown => "Unknown",
            Self::RequiresVerification => "Verify",
            Self::ProviderBlocked => "Blocked",
        }
    }

    pub fn is_usable(&self) -> bool {
        matches!(self, Self::Supported | Self::PreprocessedSupported)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ModalityKind {
    Text,
    Image,
    Pdf,
    Document,
    Spreadsheet,
    Presentation,
    Audio,
    Video,
    Code,
    Archive,
    Other,
}

impl ModalityKind {
    pub fn from_attachment(att: &ComposerAttachment) -> Self {
        let ext = att.ext.trim().to_ascii_lowercase();
        if att.is_image {
            return Self::Image;
        }
        match ext.as_str() {
            "pdf" => Self::Pdf,
            "docx" | "doc" | "odt" | "txt" | "md" | "markdown" | "rtf" => Self::Document,
            "xlsx" | "xls" | "csv" | "ods" => Self::Spreadsheet,
            "pptx" | "ppt" | "odp" => Self::Presentation,
            "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" => Self::Audio,
            "mp4" | "mov" | "mkv" | "webm" | "avi" => Self::Video,
            "zip" => Self::Archive,
            "py" | "rs" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "cc" | "h" | "hpp"
            | "json" | "xml" | "yaml" | "yml" | "toml" | "html" | "htm" | "sql" | "css"
            | "sh" | "ps1" | "log" | "go" | "java" | "kt" | "rb" | "php" => Self::Code,
            _ => match att.category.as_str() {
                "IMAGE" => Self::Image,
                "PDF" => Self::Pdf,
                "DOCUMENT" | "DOC" => Self::Document,
                "SPREADSHEET" | "SHEET" => Self::Spreadsheet,
                "PRESENTATION" | "SLIDES" => Self::Presentation,
                "AUDIO" => Self::Audio,
                "VIDEO" => Self::Video,
                "CODE" => Self::Code,
                "ARCHIVE" => Self::Archive,
                _ => Self::Other,
            },
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Image => "Image",
            Self::Pdf => "PDF",
            Self::Document => "Document",
            Self::Spreadsheet => "Spreadsheet",
            Self::Presentation => "Presentation",
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Code => "Code",
            Self::Archive => "Archive",
            Self::Other => "File",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum CapabilityOrigin {
    ServerProbed,
    ManualOverride,
    ProviderBaseline,
    DomInspected,
    #[default]
    HeuristicConservative,
}

impl CapabilityOrigin {
    pub fn label(&self) -> &'static str {
        match self {
            Self::ServerProbed => "Probed",
            Self::ManualOverride => "Manual Override",
            Self::ProviderBaseline => "Provider Profile",
            Self::DomInspected => "DOM Verified",
            Self::HeuristicConservative => "Heuristic",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentCapabilityProfile {
    pub origin: CapabilityOrigin,
    pub text: CapabilityState,
    pub vision: CapabilityState,
    pub pdf: CapabilityState,
    pub document: CapabilityState,
    pub spreadsheet: CapabilityState,
    pub presentation: CapabilityState,
    pub code: CapabilityState,
    pub audio: CapabilityState,
    pub video: CapabilityState,
    pub archive: CapabilityState,
    pub streaming: CapabilityState,
    pub tools: CapabilityState,
    pub context_length: u32,
    pub max_file_bytes: u64,
    pub max_files_per_turn: usize,
    pub accepted_web_extensions: Vec<String>,
    pub notes: Vec<String>,
}

impl AgentCapabilityProfile {
    pub fn for_local_profile(prof: &LocalModelProfile) -> Self {
        let caps = &prof.capabilities;
        let vision = if caps.vision {
            CapabilityState::Supported
        } else if caps.vision_probed == Some(false) {
            CapabilityState::Unsupported
        } else {
            CapabilityState::Unsupported
        };

        let origin = if caps.manual_override {
            CapabilityOrigin::ManualOverride
        } else if caps.vision_probed.is_some() || caps.tools_probed.is_some() {
            CapabilityOrigin::ServerProbed
        } else {
            CapabilityOrigin::HeuristicConservative
        };

        Self {
            origin,
            text: CapabilityState::Supported,
            vision,
            // PDFs/Docs/Sheets/Slides/Code are safely preprocessed into structured text when extractable;
            // scanned image-only PDFs can also render to PNGs if `vision` is Supported.
            pdf: CapabilityState::PreprocessedSupported,
            document: CapabilityState::PreprocessedSupported,
            spreadsheet: CapabilityState::PreprocessedSupported,
            presentation: CapabilityState::PreprocessedSupported,
            code: CapabilityState::PreprocessedSupported,
            audio: if caps.audio {
                CapabilityState::Supported
            } else {
                CapabilityState::Unsupported
            },
            video: if caps.video {
                CapabilityState::Supported
            } else {
                CapabilityState::Unsupported
            },
            archive: CapabilityState::PreprocessedSupported,
            streaming: if caps.streaming {
                CapabilityState::Supported
            } else {
                CapabilityState::Unsupported
            },
            tools: if caps.tools {
                CapabilityState::Supported
            } else {
                CapabilityState::Unknown
            },
            context_length: caps.context_length.max(2048),
            max_file_bytes: 32 * 1024 * 1024,
            max_files_per_turn: 8,
            accepted_web_extensions: Vec::new(),
            notes: vec![format!(
                "Context window {} tokens • {}",
                caps.context_length,
                origin.label()
            )],
        }
    }

    pub fn for_web_provider(provider: ProviderType, dom_accept: Option<&[String]>) -> Self {
        let (vision, pdf, doc, sheet, slides, code, audio, video, ctx, max_files, exts) = match provider {
            ProviderType::ChatGPT => (
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Unsupported,
                CapabilityState::Unsupported,
                128_000,
                10,
                vec!["png", "jpg", "jpeg", "webp", "gif", "pdf", "docx", "txt", "md", "rtf", "xlsx", "csv", "pptx", "py", "rs", "js", "ts", "json"],
            ),
            ProviderType::Claude => (
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::PreprocessedSupported,
                CapabilityState::Supported,
                CapabilityState::Unsupported,
                CapabilityState::Unsupported,
                200_000,
                5,
                vec!["png", "jpg", "jpeg", "webp", "gif", "pdf", "docx", "txt", "md", "csv", "py", "rs", "js", "ts", "json"],
            ),
            ProviderType::Gemini => (
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::PreprocessedSupported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                1_000_000,
                10,
                vec!["png", "jpg", "jpeg", "webp", "gif", "pdf", "txt", "md", "docx", "csv", "xlsx", "mp3", "wav", "m4a", "mp4", "mov", "webm", "py", "rs", "js", "ts", "json"],
            ),
            ProviderType::Grok => (
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::PreprocessedSupported,
                CapabilityState::PreprocessedSupported,
                CapabilityState::Supported,
                CapabilityState::Unsupported,
                CapabilityState::Unsupported,
                128_000,
                10,
                vec!["png", "jpg", "jpeg", "webp", "gif", "pdf", "txt", "md", "csv", "py", "rs", "js", "ts", "json"],
            ),
            ProviderType::DeepSeek | ProviderType::Kimi | ProviderType::Qwen | ProviderType::Mistral | ProviderType::Perplexity => (
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::PreprocessedSupported,
                CapabilityState::PreprocessedSupported,
                CapabilityState::Supported,
                CapabilityState::Unsupported,
                CapabilityState::Unsupported,
                64_000,
                5,
                vec!["png", "jpg", "jpeg", "webp", "pdf", "txt", "md", "docx", "csv", "py", "js", "ts", "json"],
            ),
            ProviderType::ZaiGlm | ProviderType::Genspark | ProviderType::MetaAi => (
                CapabilityState::Supported,
                CapabilityState::Supported,
                CapabilityState::PreprocessedSupported,
                CapabilityState::PreprocessedSupported,
                CapabilityState::PreprocessedSupported,
                CapabilityState::Supported,
                CapabilityState::Unsupported,
                CapabilityState::Unsupported,
                64_000,
                5,
                vec!["png", "jpg", "jpeg", "webp", "pdf", "txt", "md", "csv", "json"],
            ),
        };

        let mut accepted: Vec<String> = exts.into_iter().map(|s| s.to_string()).collect();
        let mut origin = CapabilityOrigin::ProviderBaseline;
        if let Some(live) = dom_accept {
            if !live.is_empty() {
                origin = CapabilityOrigin::DomInspected;
                for item in live {
                    let clean = item.trim().trim_start_matches('.').to_ascii_lowercase();
                    if !clean.is_empty() && !accepted.iter().any(|e| e == &clean) {
                        accepted.push(clean);
                    }
                }
            }
        }

        Self {
            origin,
            text: CapabilityState::Supported,
            vision,
            pdf,
            document: doc,
            spreadsheet: sheet,
            presentation: slides,
            code,
            audio,
            video,
            archive: CapabilityState::PreprocessedSupported,
            streaming: CapabilityState::Supported,
            tools: CapabilityState::Supported,
            context_length: ctx,
            max_file_bytes: 50 * 1024 * 1024,
            max_files_per_turn: max_files,
            accepted_web_extensions: accepted,
            notes: vec![format!("{} web UI ({})", provider.display_name(), origin.label())],
        }
    }

    pub fn state_for_modality(&self, m: ModalityKind) -> CapabilityState {
        match m {
            ModalityKind::Text => self.text,
            ModalityKind::Image => self.vision,
            ModalityKind::Pdf => self.pdf,
            ModalityKind::Document => self.document,
            ModalityKind::Spreadsheet => self.spreadsheet,
            ModalityKind::Presentation => self.presentation,
            ModalityKind::Code => self.code,
            ModalityKind::Audio => self.audio,
            ModalityKind::Video => self.video,
            ModalityKind::Archive => self.archive,
            ModalityKind::Other => CapabilityState::Unsupported,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DeliveryRoutePlan {
    NativeBrowserUpload,
    MultimodalVisionImage,
    PreprocessedTextExtraction,
    BlockedIncompatible,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipientAttachmentCompatibility {
    pub recipient_id: String,
    pub recipient_name: String,
    pub is_web_agent: bool,
    pub is_local_model: bool,
    pub attachment_id: String,
    pub filename: String,
    pub modality: ModalityKind,
    pub capability_state: CapabilityState,
    pub route: DeliveryRoutePlan,
    pub badge_text: String,
    pub explanation: String,
    pub can_override_vision: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PreSendCompatibilityReport {
    pub entries: Vec<RecipientAttachmentCompatibility>,
    pub has_blocked: bool,
    pub has_preprocessed: bool,
    pub blocked_count: usize,
    pub summary_line: String,
}

pub fn evaluate_attachment_compatibility(
    targets: &[UiParticipant],
    local_profiles: &[LocalModelProfile],
    attachments: &[ComposerAttachment],
    vision_overrides: &std::collections::HashSet<String>,
) -> PreSendCompatibilityReport {
    let mut report = PreSendCompatibilityReport::default();
    if attachments.is_empty() || targets.is_empty() {
        return report;
    }

    for target in targets {
        let local_prof = local_profiles.iter().find(|p| {
            target.id == p.id
                || target.id == format!("local-{}", p.id)
                || (!p.handle.is_empty() && target.handle.eq_ignore_ascii_case(&p.handle))
                || target.provider_model.contains(&p.endpoint_url) && target.provider_model.contains(&p.model_id)
        });
        let web_prov = if local_prof.is_none() {
            ProviderType::from_str_loose(&target.provider_model)
                .or_else(|| ProviderType::from_str_loose(&target.display_name))
                .or_else(|| ProviderType::from_str_loose(&target.handle))
        } else {
            None
        };

        let mut cap_prof = if let Some(lp) = local_prof {
            let mut adjusted = lp.clone();
            if vision_overrides.contains(&lp.id) || vision_overrides.contains(&target.id) {
                adjusted.capabilities.vision = true;
                adjusted.capabilities.manual_override = true;
            }
            AgentCapabilityProfile::for_local_profile(&adjusted)
        } else if let Some(wp) = web_prov {
            AgentCapabilityProfile::for_web_provider(wp, None)
        } else {
            // Built-in / synthetic assistant
            AgentCapabilityProfile {
                origin: CapabilityOrigin::ProviderBaseline,
                text: CapabilityState::Supported,
                vision: CapabilityState::Unsupported,
                pdf: CapabilityState::PreprocessedSupported,
                document: CapabilityState::PreprocessedSupported,
                spreadsheet: CapabilityState::PreprocessedSupported,
                presentation: CapabilityState::PreprocessedSupported,
                code: CapabilityState::PreprocessedSupported,
                audio: CapabilityState::Unsupported,
                video: CapabilityState::Unsupported,
                archive: CapabilityState::PreprocessedSupported,
                streaming: CapabilityState::Supported,
                tools: CapabilityState::Unsupported,
                context_length: 32_768,
                max_file_bytes: 20 * 1024 * 1024,
                max_files_per_turn: 5,
                accepted_web_extensions: Vec::new(),
                notes: vec!["Built-in room assistant".into()],
            }
        };

        if let Some(lp) = local_prof {
            if cap_prof.context_length < 2048 {
                cap_prof.notes.push(format!("Small context {} tokens", lp.capabilities.context_length));
            }
        }

        for att in attachments {
            let modality = ModalityKind::from_attachment(att);
            let ext_l = att.ext.trim().to_ascii_lowercase();
            let size_ok = att.byte_size <= cap_prof.max_file_bytes;

            let (route, state, badge, explanation, can_ov) = if !size_ok {
                (
                    DeliveryRoutePlan::BlockedIncompatible,
                    CapabilityState::ProviderBlocked,
                    format!("✗ Too large ({})", target.display_name),
                    format!(
                        "'{}' exceeds {}'s {} MB per-file limit.",
                        att.filename,
                        target.display_name,
                        cap_prof.max_file_bytes / (1024 * 1024)
                    ),
                    false,
                )
            } else if let Some(wp) = web_prov {
                let state = cap_prof.state_for_modality(modality);
                let accept_ext = cap_prof.accepted_web_extensions.is_empty()
                    || cap_prof.accepted_web_extensions.iter().any(|e| e == &ext_l);

                match state {
                    CapabilityState::Supported if accept_ext => (
                        DeliveryRoutePlan::NativeBrowserUpload,
                        CapabilityState::Supported,
                        format!("↑ Upload → {}", target.display_name),
                        format!(
                            "Uploads actual bytes directly into {} web composer and verifies preview.",
                            wp.display_name()
                        ),
                        false,
                    ),
                    CapabilityState::PreprocessedSupported | CapabilityState::Supported => {
                        if matches!(
                            modality,
                            ModalityKind::Document
                                | ModalityKind::Spreadsheet
                                | ModalityKind::Presentation
                                | ModalityKind::Code
                                | ModalityKind::Pdf
                                | ModalityKind::Archive
                        ) {
                            (
                                DeliveryRoutePlan::PreprocessedTextExtraction,
                                CapabilityState::PreprocessedSupported,
                                format!("📄 Extract → {}", target.display_name),
                                format!(
                                    "{} may not accept raw '.{}' upload directly; structured text will be extracted.",
                                    wp.display_name(),
                                    ext_l
                                ),
                                false,
                            )
                        } else {
                            (
                                DeliveryRoutePlan::BlockedIncompatible,
                                CapabilityState::Unsupported,
                                format!("✗ Unsupported ({})", target.display_name),
                                format!(
                                    "{} does not accept '{}' ({}) attachments natively.",
                                    wp.display_name(),
                                    att.filename,
                                    modality.label()
                                ),
                                false,
                            )
                        }
                    }
                    _ => (
                        DeliveryRoutePlan::BlockedIncompatible,
                        state,
                        format!("✗ No {} ({})", modality.label(), target.display_name),
                        format!(
                            "{} does not support {} attachments.",
                            wp.display_name(),
                            modality.label().to_lowercase()
                        ),
                        false,
                    ),
                }
            } else {
                // Local model or built-in agent
                let state = cap_prof.state_for_modality(modality);
                match modality {
                    ModalityKind::Image => {
                        if state == CapabilityState::Supported {
                            (
                                DeliveryRoutePlan::MultimodalVisionImage,
                                CapabilityState::Supported,
                                format!("🖼 Vision → {}", target.display_name),
                                format!("Sends encoded image pixels to vision-capable model {}.", target.display_name),
                                false,
                            )
                        } else {
                            (
                                DeliveryRoutePlan::BlockedIncompatible,
                                CapabilityState::Unsupported,
                                format!("✗ Vision needed ({})", target.display_name),
                                format!(
                                    "{} is text-only ({}) and cannot inspect '{}'. Switch to a vision model, strip for this model, or enable Vision Override if you know it is multimodal.",
                                    target.display_name,
                                    cap_prof.origin.label(),
                                    att.filename
                                ),
                                true,
                            )
                        }
                    }
                    ModalityKind::Document
                    | ModalityKind::Spreadsheet
                    | ModalityKind::Presentation
                    | ModalityKind::Code
                    | ModalityKind::Pdf
                    | ModalityKind::Archive => (
                        DeliveryRoutePlan::PreprocessedTextExtraction,
                        CapabilityState::PreprocessedSupported,
                        format!("📄 Extracted → {}", target.display_name),
                        format!(
                            "Extracts clean text/structure from '{}' for {} (context {} tokens).",
                            att.filename, target.display_name, cap_prof.context_length
                        ),
                        false,
                    ),
                    ModalityKind::Audio | ModalityKind::Video | ModalityKind::Other => {
                        if state == CapabilityState::Supported {
                            (
                                DeliveryRoutePlan::MultimodalVisionImage,
                                CapabilityState::Supported,
                                format!("🎧 Native → {}", target.display_name),
                                format!("Model reports {} capability.", modality.label()),
                                false,
                            )
                        } else {
                            (
                                DeliveryRoutePlan::BlockedIncompatible,
                                CapabilityState::Unsupported,
                                format!("✗ No {} ({})", modality.label(), target.display_name),
                                format!(
                                    "{} cannot process {} files directly without audio/video transcription configured.",
                                    target.display_name,
                                    modality.label().to_lowercase()
                                ),
                                false,
                            )
                        }
                    }
                    ModalityKind::Text => (
                        DeliveryRoutePlan::PreprocessedTextExtraction,
                        CapabilityState::PreprocessedSupported,
                        format!("📄 Text → {}", target.display_name),
                        "Text content included in model prompt.".into(),
                        false,
                    ),
                }
            };

            if route == DeliveryRoutePlan::BlockedIncompatible {
                report.has_blocked = true;
                report.blocked_count += 1;
            }
            if route == DeliveryRoutePlan::PreprocessedTextExtraction {
                report.has_preprocessed = true;
            }

            report.entries.push(RecipientAttachmentCompatibility {
                recipient_id: target.id.clone(),
                recipient_name: target.display_name.clone(),
                is_web_agent: web_prov.is_some(),
                is_local_model: local_prof.is_some(),
                attachment_id: att.id.clone(),
                filename: att.filename.clone(),
                modality,
                capability_state: state,
                route,
                badge_text: badge,
                explanation,
                can_override_vision: can_ov,
            });
        }
    }

    if report.has_blocked {
        report.summary_line = format!(
            "{} incompatible recipient/attachment pair(s). Review options before sending.",
            report.blocked_count
        );
    } else if report.has_preprocessed {
        report.summary_line = "Compatible: web agents receive real uploads; local models receive extracted text/vision.".into();
    } else {
        report.summary_line = "All staged attachments verified compatible with selected recipients.".into();
    }

    report
}
