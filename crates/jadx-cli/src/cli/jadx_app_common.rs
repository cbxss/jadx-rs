// Ported from jadx-cli/src/main/java/jadx/cli/JadxAppCommon.java

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::security::i_jadx_security::IJadxSecurity;
use jadx_core::api::security::impl_::jadx_security::JadxSecurity;
use jadx_core::api::security::jadx_security_flag::{self, JadxSecurityFlag};
use jadx_app_commons::commons::app::jadx_common_env;
use jadx_java::java::util::EnumSet;
use jadx_java::shared::Shared;
use jadx_zip::zip::security::disabled_zip_security::DisabledZipSecurity;
use jadx_zip::zip::security::i_jadx_zip_security::IJadxZipSecurity;
use jadx_zip::zip::security::jadx_zip_security::JadxZipSecurity;


/// Java `public class JadxAppCommon` has only static members (implicit default constructor, never
/// instantiated), so they are free functions in this module.
///
/// Java `public static void applyEnvVars(JadxArgs jadxArgs)`.
pub fn apply_env_vars(jadx_args: &mut JadxArgs) {
	let zip_security: Shared<dyn IJadxZipSecurity>;
	let mut flags: EnumSet<JadxSecurityFlag>;

	if jadx_common_env::get_bool("JADX_DISABLE_ALL_SECURITY_FLAGS", false) {
		flags = jadx_security_flag::none();
	} else {
		flags = jadx_security_flag::all();
		if jadx_common_env::get_bool("JADX_DISABLE_XML_SECURITY", false) {
			flags.remove(JadxSecurityFlag::SECURE_XML_PARSER);
			// TODO: not related to 'xml security', but kept for compatibility
			flags.remove(JadxSecurityFlag::VERIFY_APP_PACKAGE);
		}
	}

	let disable_zip_security: bool = jadx_common_env::get_bool("JADX_DISABLE_ZIP_SECURITY", false);
	if disable_zip_security {
		flags.remove(JadxSecurityFlag::SECURE_ZIP_READER);
		zip_security = Shared::new(DisabledZipSecurity::instance()).upcast(|a| a as _);
	} else {
		let mut jadx_zip_security = JadxZipSecurity::new();
		let max_zip_entries_count: i32 = jadx_common_env::get_int("JADX_ZIP_MAX_ENTRIES_COUNT", -2);
		if max_zip_entries_count != -2 {
			jadx_zip_security.set_max_entries_count(max_zip_entries_count);
		}
		let zip_bomb_min_uncompressed_size: i32 = jadx_common_env::get_int("JADX_ZIP_BOMB_MIN_UNCOMPRESSED_SIZE", -2);
		if zip_bomb_min_uncompressed_size != -2 {
			jadx_zip_security.set_zip_bomb_min_uncompressed_size(zip_bomb_min_uncompressed_size);
		}
		let set_zip_bomb_detection_factor: i32 = jadx_common_env::get_int("JADX_ZIP_BOMB_DETECTION_FACTOR", -2);
		if set_zip_bomb_detection_factor != -2 {
			jadx_zip_security.set_zip_bomb_detection_factor(set_zip_bomb_detection_factor);
		}
		zip_security = Shared::new(jadx_zip_security).upcast(|a| a as _);
	}
	let security: Shared<dyn IJadxSecurity> =
		Shared::new(JadxSecurity::new_set_i_jadx_zip_security(flags, zip_security)).upcast(|a| a as _);
	jadx_args.set_security(security);
}
