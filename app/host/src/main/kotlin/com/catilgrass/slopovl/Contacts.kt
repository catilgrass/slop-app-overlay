package com.catilgrass.slopovl

import android.content.SharedPreferences

internal data class Contact(val name: String, val number: String)

internal class ContactStore(private val prefs: SharedPreferences) {
    fun load(): List<Contact> {
        val contacts = mutableListOf<Contact>()
        for (index in 0 until MAX_CONTACTS) {
            val name = prefs.getString("contact_name_$index", null)?.trim().orEmpty()
            val number = prefs.getString("contact_number_$index", null)?.trim().orEmpty()
            if (name.isNotEmpty() && number.isNotEmpty()) {
                contacts += Contact(name, number)
            }
        }
        return contacts
    }

    fun save(contacts: List<Contact>) {
        val editor = prefs.edit()
        for (index in 0 until MAX_CONTACTS) {
            editor.remove("contact_name_$index")
            editor.remove("contact_number_$index")
            val contact = contacts.getOrNull(index)
            if (contact != null) {
                editor.putString("contact_name_$index", contact.name)
                editor.putString("contact_number_$index", contact.number)
            }
        }
        editor.apply()
    }

    companion object {
        const val MAX_CONTACTS = 3
    }
}
