// Ported from jadx-cli/src/main/java/jadx/cli/JadxAppCommon.java

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::security::i_jadx_security::IJadxSecurity;
use jadx_core::api::security::impl_::jadx_security::JadxSecurity;
use jadx_core::api::security::jadx_security_flag::{self, JadxSecurityFlag};
use jadx_java::java::util::EnumSet;
use jadx_java::shared::Shared;
use jadx_zip::zip::security::disabled_zip_security::DisabledZipSecurity;
use jadx_zip::zip::security::i_jadx_zip_security::IJadxZipSecurity;
use jadx_zip::zip::security::jadx_zip_security::JadxZipSecurity;

// NOTE (guide gap): `JadxCommonEnv` (jadx-commons/jadx-app-commons, `jadx.commons.app`) is not in
// `port-map.tsv` and not in `TYPES.tsv`, so its `getBool` / `getInt` reads are `todo!` at each call
// site, keeping Java's control flow and evaluation order.

/// Java `public class JadxAppCommon` has only static members (implicit default constructor, never
/// instantiated), so they are free functions in this module.
///
/// Java `public static void applyEnvVars(JadxArgs jadxArgs)`.
pub fn apply_env_vars(jadx_args: &mut JadxArgs) {
	let zip_security: Shared<dyn IJadxZipSecurity>;
	let mut flags: EnumSet<JadxSecurityFlag>;

	if todo!("JadxAppCommon.java:19: needs JadxCommonEnv.getBool (jadx-commons/jadx-app-commons not in port-map)") {
		flags = jadx_security_flag::none();
	} else {
		flags = jadx_security_flag::all();
		if todo!("JadxAppCommon.java:23: needs JadxCommonEnv.getBool (jadx-commons/jadx-app-commons not in port-map)") {
			flags.remove(JadxSecurityFlag::SECURE_XML_PARSER);
			// TODO: not related to 'xml security', but kept for compatibility
			flags.remove(JadxSecurityFlag::VERIFY_APP_PACKAGE);
		}
	}

	let disable_zip_security: bool = todo!("JadxAppCommon.java:30: needs JadxCommonEnv.getBool (jadx-commons/jadx-app-commons not in port-map)");
	if disable_zip_security {
		flags.remove(JadxSecurityFlag::SECURE_ZIP_READER);
		zip_security = Shared::new(DisabledZipSecurity::instance()).upcast(|a| a as _);
	} else {
		let mut jadx_zip_security = JadxZipSecurity::new();
		let max_zip_entries_count: i32 = todo!("JadxAppCommon.java:36: needs JadxCommonEnv.getInt (jadx-commons/jadx-app-commons not in port-map)");
		if max_zip_entries_count != -2 {
			jadx_zip_security.set_max_entries_count(max_zip_entries_count);
		}
		let zip_bomb_min_uncompressed_size: i32 = todo!("JadxAppCommon.java:40: needs JadxCommonEnv.getInt (jadx-commons/jadx-app-commons not in port-map)");
		if zip_bomb_min_uncompressed_size != -2 {
			jadx_zip_security.set_zip_bomb_min_uncompressed_size(zip_bomb_min_uncompressed_size);
		}
		let set_zip_bomb_detection_factor: i32 = todo!("JadxAppCommon.java:44: needs JadxCommonEnv.getInt (jadx-commons/jadx-app-commons not in port-map)");
		if set_zip_bomb_detection_factor != -2 {
			jadx_zip_security.set_zip_bomb_detection_factor(set_zip_bomb_detection_factor);
		}
		zip_security = Shared::new(jadx_zip_security).upcast(|a| a as _);
	}
	let security: Shared<dyn IJadxSecurity> =
		Shared::new(JadxSecurity::new_set_i_jadx_zip_security(flags, zip_security)).upcast(|a| a as _);
	jadx_args.set_security(security);
}
