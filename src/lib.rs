// Declare the alias table module - Purpose: Map equivalent library calls to one operation type
pub mod alias_table;
// Declare the canonical JSON module - Purpose: Fix the exact bytes of hashed and written JSON
pub mod canonical_json;
// Declare the clock module - Purpose: Inject the date so waiver tests never depend on the real day
pub mod clock;
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(feature = "cloud_storage")]
// Declare the cloud storage module - Purpose: Serve gs, s3 and abfss addresses through the storage trait when a cloud feature is built
pub mod cloud_storage;
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(feature = "google_cloud")]
// Declare the Google Cloud platform module - Purpose: The only file that names the Google client
pub mod platform_google_cloud;
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(feature = "amazon_web_services")]
// Declare the Amazon platform module - Purpose: The only file that names the Amazon client
pub mod platform_amazon_web_services;
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[cfg(feature = "microsoft_azure")]
// Declare the Azure platform module - Purpose: The only file that names the Azure client
pub mod platform_microsoft_azure;
// Declare the command line module - Purpose: Arguments, dispatch and exit codes
pub mod command_line;
// Declare the configuration module - Purpose: Merge defaults, file and options
pub mod configuration;
// Declare the difference module - Purpose: Compare two descriptions and name every drift
pub mod difference;
// Declare the error model module - Purpose: Map errors to exit codes and web statuses
pub mod error_model;
// Declare the fingerprint record module - Purpose: Hold the record types
pub mod fingerprint_record;
// Declare the fingerprinting module - Purpose: Turn one file into records and warnings
pub mod fingerprinting;
// Declare the graph parsers module - Purpose: Read TensorFlow and ONNX files without their software
pub mod graph_parsers;
// Declare the hashing module - Purpose: SHA-256 and structural hashes
pub mod hashing;
// Declare the location module - Purpose: Tell local paths from cloud addresses
pub mod location;
// Declare the matching module - Purpose: Classify pairs and build clusters
pub mod matching;
// Declare the normalization module - Purpose: Strip spelling differences
pub mod normalization;
// Declare the operation candidate module - Purpose: Share the parser output types
pub mod operation_candidate;
// Declare the operation description module - Purpose: The canonical description
pub mod operation_description;
// Declare the pattern recognizer module - Purpose: Recognize hand-written arithmetic
pub mod pattern_recognizer;
// Declare the protocol buffer reader module - Purpose: Decode graph files by hand
pub mod protobuf_reader;
// Declare the Python parser module - Purpose: Read Python source
pub mod python_parser;
// Declare the similarity module - Purpose: MinHash and SimHash sketches
pub mod similarity;
// Declare the storage adapter module - Purpose: The only door to stored files
pub mod storage_adapter;
// Declare the structured query parser module - Purpose: Read SQL text
pub mod structured_query_parser;
// Declare the syntax tree module - Purpose: The common tree
pub mod syntax_tree;
// Declare the waiver module - Purpose: Waiver rules
pub mod waiver;
// Declare the repository scanner module - Purpose: Scan a folder for duplicates
pub mod repository_scanner;
// Declare the schema registry module - Purpose: Published schemas and validation
pub mod schema_registry;
// Declare the observability module - Purpose: Logs and counters
pub mod observability;
// Declare the report writer module - Purpose: Every output format
pub mod report_writer;
// Declare the strict JSON checking module - Purpose: Refuse a JSON document that repeats a key within one object
pub mod strict_json_checking;
