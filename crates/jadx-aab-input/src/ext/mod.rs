//! Hand-written subsets of the libraries jadx-aab-input uses (PORTING.md resolved question 19n):
//! a protobuf-java 3.25.3 runtime subset (`protobuf`), the aapt2-proto 9.2.1-15009934 messages
//! (`aapt2_proto`: Resources.proto, Configuration.proto) and the bundletool 1.18.3 messages
//! (`bundletool`: BundleConfig, Files, AppDependencies). The `proto/` directories hold verbatim
//! copies of the `.proto` files shipped in those jars (reference only, not compiled).

pub mod aapt2_proto;
pub mod bundletool;
pub mod protobuf;
