//! Proc macros for teloxide_tests crate

#![allow(clippy::match_single_binding)]
#![allow(clippy::to_string_in_format_args)]

use proc_macro::TokenStream;
use quote::{quote, ToTokens};
use syn::{parse_macro_input, Data, DeriveInput, Fields, PathArguments, Type, TypeGroup};

#[proc_macro_derive(Changeable)]
pub fn changeable_derive(input: TokenStream) -> TokenStream {
    // Parse the input tokens into a syntax tree
    let input = parse_macro_input!(input as DeriveInput);

    // Used in the quasi-quotation below as `#name`
    let name = input.ident;

    // Generate an iterator over the fields
    let methods = if let Data::Struct(ref data) = input.data {
        match data.fields {
            Fields::Named(ref fields) => {
                fields.named.iter().map(|f| {
                    let field_name = &f.ident;
                    let field_type = &f.ty;
                    let field_visibility = &f.vis;
                    // If field is private, return
                    match field_visibility {
                        syn::Visibility::Public(_) => (),
                        _ => return quote! {},
                    }

                    // Because of regular macros, some of the types can be in a group
                    let type_path = match field_type {
                        syn::Type::Path(type_path) => type_path,
                        syn::Type::Group(ref type_group) => match type_group {
                            TypeGroup {
                                group_token: _,
                                ref elem,
                            } => {
                                if let syn::Type::Path(ref type_path) = **elem {
                                    type_path
                                } else {
                                    panic!("Unsupported field type")
                                }
                            }
                        },
                        _ => panic!("Unsupported field type"),
                    };

                    let last_segment = type_path.path.segments.last().unwrap();
                    if last_segment.ident == "Option" {
                        // Idk wtf this does, but somehow i managed to make it work
                        let inner_type = if let syn::PathArguments::AngleBracketed(args) =
                            &last_segment.arguments
                        {
                            if let Some(syn::GenericArgument::Type(inner_type)) = args.args.first()
                            {
                                inner_type
                            } else {
                                panic!("Unsupported Option field type")
                            }
                        } else {
                            panic!("Unsupported Option field type")
                        };

                        let doc_comment = format!("Sets the {field_name} value of the {struct_name} to value, converting it to needed Option type.", struct_name = name.to_string(), field_name = field_name.clone().unwrap().to_string());
                        quote! {
                            #[doc = #doc_comment]
                            pub fn #field_name<T: Into<#inner_type>>(mut self, value: T) -> Self {
                                self.#field_name = Some(value.into());
                                self
                            }
                        }
                    // Next is just a bunch of useful conversions, like &str to String, i64 to ChatId etc.
                    } else if last_segment.ident == "String" {
                        let doc_comment = format!("Sets the {field_name} value of the {struct_name} to value, converting it to String.

# Example
```
use teloxide_tests::{struct_name};
let builder = {struct_name}::new().{field_name}(\"test\");
assert_eq!(builder.{field_name}, \"test\".to_string());
```
", struct_name = name.to_string(), field_name = field_name.clone().unwrap().to_string());
                        quote! {
                            #[doc = #doc_comment]
                            pub fn #field_name<T: Into<String>>(mut self, value: T) -> Self {
                                self.#field_name = value.into();
                                self
                            }
                        }
                    } else if last_segment.ident == "ChatId" {
                        let doc_comment = format!("Sets the {field_name} value of the {struct_name} to value, converting it to ChatId.

# Example
```
use teloxide_tests::{struct_name};
let builder = {struct_name}::new().{field_name}(1234);
assert_eq!(builder.{field_name}, teloxide::types::ChatId(1234));
```
", field_name = field_name.clone().unwrap().to_string(), struct_name = name.to_string());
                        quote! {
                            #[doc = #doc_comment]
                            pub fn #field_name(mut self, value: i64) -> Self {
                                self.#field_name = ChatId(value);
                                self
                            }
                        }
                    } else if last_segment.ident == "UserId" {
                        let doc_comment = format!("Sets the {field_name} value of the {struct_name} to value, converting it to UserId.

# Example
```
use teloxide_tests::{struct_name};
let builder = {struct_name}::new().{field_name}(1234);
assert_eq!(builder.{field_name}, teloxide::types::UserId(1234));
```
", field_name = field_name.clone().unwrap().to_string(), struct_name = name.to_string());
                        quote! {
                            #[doc = #doc_comment]
                            pub fn #field_name(mut self, value: u64) -> Self {
                                self.#field_name = UserId(value);
                                self
                            }
                        }
                    } else if last_segment.ident == "MessageId" {
                        let doc_comment = format!("Sets the {field_name} value of the {struct_name} to value, converting it to MessageId.

# Example
```
use teloxide_tests::{struct_name};
let builder = {struct_name}::new().{field_name}(1234);
assert_eq!(builder.{field_name}, teloxide::types::MessageId(1234));
```
", field_name = field_name.clone().unwrap().to_string(), struct_name = name.to_string());
                        quote! {
                            #[doc = #doc_comment]
                            pub fn #field_name(mut self, value: i32) -> Self {
                                self.#field_name = MessageId(value);
                                self
                            }
                        }
                    } else {
                        let doc_comment = format!("Sets the {field_name} value of the {struct_name} to value.", struct_name = name.to_string(), field_name = field_name.clone().unwrap().to_string());
                        quote! {
                            #[doc = #doc_comment]
                            pub fn #field_name(mut self, value: #field_type) -> Self {
                                self.#field_name = value;
                                self
                            }
                        }
                    }
                })
            }
            _ => panic!("Changeable macro only works on structs with named fields"),
        }
    } else {
        panic!("Changeable macro only works on structs");
    };

    // Build the output
    let expanded = quote! {
        impl #name {
            #(#methods)*
        }
    };

    // Hand the output tokens back to the compiler
    TokenStream::from(expanded)
}

#[proc_macro_derive(SerializeRawFields)]
pub fn serialize_raw_fields_derive(input: TokenStream) -> TokenStream {
    // This proc macro just creates a body struct out of the raw request fields
    let input = parse_macro_input!(input as DeriveInput);

    let name = input.ident.clone();

    let fields = if let Data::Struct(data_struct) = input.data {
        data_struct.fields
    } else {
        unimplemented!();
    };

    let field_serializers = fields.iter().filter(|field| field.ident.as_ref().unwrap() != "file_name" && field.ident.as_ref().unwrap() != "file_data").map(|field| {
        let field_name = field.ident.as_ref().unwrap();
        let field_type = &field.ty;

        // Check if the field type is Option<T>
        let is_option = if let Type::Path(type_path) = field_type {
            if let Some(segment) = type_path.path.segments.last() {
                if segment.ident == "Option" {
                    if let PathArguments::AngleBracketed(args) = &segment.arguments {
                        args.args.len() == 1
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };

        let key = field_name.to_string();

        if field_type.clone().to_token_stream().to_string() == syn::parse_str::<syn::Type>("Option<String>").unwrap().to_token_stream().to_string() {
            quote! {
                #field_name: fields.get(#key).cloned(),
            }
        } else if field_type.clone().to_token_stream().to_string() == syn::parse_str::<syn::Type>("String").unwrap().to_token_stream().to_string() {
            quote! {
                #field_name: fields.get(#key)?.to_string(),
            }
        } else if !is_option {
            quote! {
                #field_name: serde_json::from_str(&fields.get(#key).unwrap_or(&String::new())).ok()?,
            }
        } else {
            quote! {
                #field_name: fields.get(#key).map(|field| serde_json::from_str(field)).transpose().ok()?,
            }
        }
    });

    let expanded = quote! {
        impl SerializeRawFields for #name {
            fn serialize_raw_fields(
                fields: &HashMap<String, String>,
                attachments: &HashMap<String, Attachment>,
                file_type: FileType,
            ) -> Option<Self> {
                let (primary, fallback_name) = file_type.field_and_fallback_filename();
                let (file_name, file_data) = match fields.get(primary) {
                    Some(reference) => {
                        if let Some(key) = reference.strip_prefix("attach://") {
                            let file = attachments.get(key)?;
                            (file.file_name.clone(), file.file_data.clone())
                        } else {
                            (fallback_name.to_owned(), reference.as_bytes().to_vec())
                        }
                    }
                    None => {
                        let file = attachments.get(primary)?;
                        (file.file_name.clone(), file.file_data.clone())
                    }
                };

                Some(#name {
                    file_name,
                    file_data,
                    #(#field_serializers)*
                })
            }
        }
    };

    TokenStream::from(expanded)
}
